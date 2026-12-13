"""Regression tests for hosted E2E workflow and account-restoration precision."""

from pathlib import Path

import pytest
from e2e_account_cases import (
    ACCOUNT_R6_CASES,
    ACCOUNT_R6_IDS,
    WORKFLOW_SCOPE_CASES,
    WORKFLOW_SCOPE_IDS,
)
from e2e_cleanup_cases import HOSTED_CLEAN_WORKFLOW, repo_with_files
from whole_project import validate_whole_project


@pytest.mark.parametrize(
    ("files", "should_pass", "match"),
    WORKFLOW_SCOPE_CASES,
    ids=WORKFLOW_SCOPE_IDS,
)
def test_hosted_e2e_workflow_and_scope_round1_cases(
    tmp_path: Path, files: dict[str, str], should_pass: bool, match: str
) -> None:
    root = repo_with_files(tmp_path / "wf-r1", files)
    if should_pass:
        validate_whole_project(root)
    else:
        with pytest.raises(ValueError, match=match):
            validate_whole_project(root)


@pytest.mark.parametrize(
    ("files", "should_pass", "match"),
    [
        (
            {
                ".github/workflows/e2e.yml": HOSTED_CLEAN_WORKFLOW,
                "e2e/multiline.spec.ts": (
                    'import { test } from "@playwright/test";\n'
                    'test("multiline", async () => {\n'
                    "  await supabase.auth.admin.updateUserById(id, {\n"
                    '    password: "tmp",\n'
                    "  });\n"
                    "});\n"
                ),
            },
            False,
            "password",
        ),
        (
            {
                ".github/workflows/e2e.yml": HOSTED_CLEAN_WORKFLOW,
                "e2e/multiline-role.spec.ts": (
                    'import { test } from "@playwright/test";\n'
                    'test("multiline role", async () => {\n'
                    '  await db.from("profiles").update({\n'
                    '    role: "admin",\n'
                    "  });\n"
                    "});\n"
                ),
            },
            False,
            "role",
        ),
        (
            {
                ".github/workflows/e2e.yml": HOSTED_CLEAN_WORKFLOW,
                "e2e/multiline-signout.spec.ts": (
                    'import { test } from "@playwright/test";\n'
                    'test("multiline signout", async () => {\n'
                    "  await supabase.auth.signOut({\n"
                    '    scope: "global",\n'
                    "  });\n"
                    "});\n"
                ),
            },
            False,
            "session",
        ),
        (
            {
                ".github/workflows/e2e.yml": HOSTED_CLEAN_WORKFLOW,
                "e2e/visibility.spec.ts": (
                    'import { test } from "@playwright/test";\n'
                    'test("checks form visible", async ({ page }) => {\n'
                    '  await page.getByLabel("New password").isVisible();\n'
                    "});\n"
                ),
            },
            True,
            "",
        ),
        (
            {
                ".github/workflows/e2e.yml": HOSTED_CLEAN_WORKFLOW,
                "e2e/visibility-finally.spec.ts": (
                    'import { test } from "@playwright/test";\n'
                    'test("visibility check does not restore", async ({ page }) => {\n'
                    '  try { await auth.updatePassword("orig", "tmp"); }\n'
                    '  finally { await page.getByLabel("New password").isVisible(); }\n'
                    "});\n"
                ),
            },
            False,
            "password",
        ),
        (
            {
                ".github/workflows/e2e.yml": HOSTED_CLEAN_WORKFLOW,
                "e2e/expect-write.spec.ts": (
                    'import { expect, test } from "@playwright/test";\n'
                    'test("expect wraps write", async () => {\n'
                    '  expect(await auth.updatePassword("old", "tmp")).toBeTruthy();\n'
                    "});\n"
                ),
            },
            False,
            "password",
        ),
        (
            {
                ".github/workflows/e2e.yml": HOSTED_CLEAN_WORKFLOW,
                "e2e/delete-session-finally.spec.ts": (
                    'import { test } from "@playwright/test";\n'
                    'test("deletes sessions in finally", async () => {\n'
                    "  try { await account.deleteSessions(); }\n"
                    "  finally { await account.deleteSessions(); }\n"
                    "});\n"
                ),
            },
            False,
            "session",
        ),
        (
            {
                ".github/workflows/e2e.yml": HOSTED_CLEAN_WORKFLOW,
                "e2e/only-in-finally.spec.ts": (
                    'import { test } from "@playwright/test";\n'
                    'test("revokes only in finally", async () => {\n'
                    "  try { await checkPage(); }\n"
                    "  finally { await account.deleteSessions(); }\n"
                    "});\n"
                ),
            },
            False,
            "session",
        ),
        (
            {
                ".github/workflows/e2e.yml": HOSTED_CLEAN_WORKFLOW,
                "e2e/aliased-test.spec.ts": (
                    'import { test as staffTest } from "@playwright/test";\n'
                    'staffTest.afterEach(async () => { await auth.updatePassword("tmp", "orig"); });\n'
                    'staffTest("updates pw", async () => { await auth.updatePassword("orig", "tmp"); });\n'
                ),
            },
            True,
            "",
        ),
        (
            {
                ".github/workflows/e2e.yml": HOSTED_CLEAN_WORKFLOW,
                "e2e/catch-covered.spec.ts": (
                    'import { test } from "@playwright/test";\n'
                    'test("mutates in catch", async () => {\n'
                    "  try { await checkPage(); }\n"
                    '  catch { await auth.updatePassword("orig", "tmp"); }\n'
                    '  finally { await auth.updatePassword("tmp", "orig"); }\n'
                    "});\n"
                ),
            },
            True,
            "",
        ),
        (
            {
                ".github/workflows/e2e.yml": HOSTED_CLEAN_WORKFLOW,
                "e2e/test_py_comment.py": (
                    "# A comment before try/finally must not shift AST offsets.\n"
                    "def test_comment_and_except() -> None:\n"
                    "    try:\n"
                    "        check_page()\n"
                    "    except RuntimeError:\n"
                    '        auth.update_password("staff", "tmp")\n'
                    "    else:\n"
                    '        auth.update_password("staff", "tmp2")\n'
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
                "e2e/test_late_finalizer.py": (
                    "def _restore() -> None:\n"
                    '    auth.update_password("staff", "orig")\n'
                    "def test_late(request) -> None:\n"
                    '    auth.update_password("staff", "tmp")\n'
                    "    assert check_saved()\n"
                    "    request.addfinalizer(_restore)\n"
                ),
            },
            False,
            "password",
        ),
        (
            {
                ".github/workflows/e2e.yml": HOSTED_CLEAN_WORKFLOW,
                "e2e/test_eager_finalizer.py": (
                    "def test_eager(request) -> None:\n"
                    '    request.addfinalizer(auth.update_password("staff", "orig"))\n'
                    '    auth.update_password("staff", "tmp")\n'
                ),
            },
            False,
            "password",
        ),
        (
            {
                ".github/workflows/e2e.yml": HOSTED_CLEAN_WORKFLOW,
                "e2e/test_if_finalizer.py": (
                    "def test_if_guard(request) -> None:\n"
                    "    if restore_password():\n"
                    "        request.addfinalizer(page.close)\n"
                    '    auth.update_password("staff", "tmp")\n'
                ),
            },
            False,
            "password",
        ),
        (
            {
                ".github/workflows/e2e.yml": HOSTED_CLEAN_WORKFLOW,
                "e2e/test_setup_teardown.py": (
                    "import unittest\n"
                    "class StaffCase(unittest.TestCase):\n"
                    "    def setUp(self) -> None:\n"
                    '        auth.update_password("staff", "tmp")\n'
                    "    def tearDown(self) -> None:\n"
                    '        auth.update_password("staff", "orig")\n'
                    "    def test_ok(self) -> None:\n"
                    "        pass\n"
                ),
            },
            False,
            "password",
        ),
        (
            {
                ".github/workflows/e2e.yml": HOSTED_CLEAN_WORKFLOW,
                "e2e/test_transitive_fixture.py": (
                    "import pytest\n"
                    "@pytest.fixture\n"
                    "def staff_guard():\n"
                    "    yield\n"
                    '    auth.update_password("staff", "orig")\n'
                    "@pytest.fixture\n"
                    "def client(staff_guard):\n"
                    "    return object()\n"
                    "def test_with_client(client) -> None:\n"
                    '    auth.update_password("staff", "tmp")\n'
                ),
            },
            True,
            "",
        ),
        (
            {
                ".github/workflows/e2e.yml": HOSTED_CLEAN_WORKFLOW,
                "e2e/test_two_classes.py": (
                    "import unittest\n"
                    "class FirstCase(unittest.TestCase):\n"
                    "    def _restore(self) -> None:\n"
                    '        auth.update_password("staff", "orig")\n'
                    "    def test_first(self) -> None:\n"
                    "        self.addCleanup(self._restore)\n"
                    '        auth.update_password("staff", "tmp")\n'
                    "class SecondCase(unittest.TestCase):\n"
                    "    def _restore(self) -> None:\n"
                    "        page.close()\n"
                    "    def test_second(self) -> None:\n"
                    "        self.addCleanup(self._restore)\n"
                    "        pass\n"
                ),
            },
            True,
            "",
        ),
        (
            {
                ".github/workflows/e2e.yml": HOSTED_CLEAN_WORKFLOW,
                "e2e/test_nested_finalizer.py": (
                    "def test_nested(request) -> None:\n"
                    "    def _restore() -> None:\n"
                    '        auth.update_password("staff", "orig")\n'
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
                "e2e/nested-call-update.spec.ts": (
                    'import { test } from "@playwright/test";\n'
                    'test("nested call id", async () => {\n'
                    "  await supabase.auth.admin.updateUserById(\n"
                    "    getStaffUserId(),\n"
                    "    { password: temporary },\n"
                    "  );\n"
                    "});\n"
                ),
            },
            False,
            "password",
        ),
        (
            {
                ".github/workflows/e2e.yml": HOSTED_CLEAN_WORKFLOW,
                "e2e/multiline-visible-then-click.spec.ts": (
                    'import { test } from "@playwright/test";\n'
                    'test("visible then dismiss", async ({ page }) => {\n'
                    '  await page.getByLabel("New password")\n'
                    "    .isVisible();\n"
                    '  await page.getByRole("button", { name: "Dismiss" }).click();\n'
                    "});\n"
                ),
            },
            True,
            "",
        ),
        (
            {
                ".github/workflows/e2e.yml": HOSTED_CLEAN_WORKFLOW,
                "e2e/delete-then-signin-finally.spec.ts": (
                    'import { test } from "@playwright/test";\n'
                    'test("deletes again in finally", async () => {\n'
                    "  try { await account.deleteSessions(); }\n"
                    "  finally { await account.deleteSessions(); await signInAsStaff(); }\n"
                    "});\n"
                ),
            },
            False,
            "session",
        ),
        (
            {
                ".github/workflows/e2e.yml": HOSTED_CLEAN_WORKFLOW,
                "e2e/test_autouse_late_finalizer.py": (
                    "import pytest\n"
                    "def _restore() -> None:\n"
                    '    auth.update_password("staff", "orig")\n'
                    "@pytest.fixture(autouse=True)\n"
                    "def staff_pw(request) -> None:\n"
                    '    auth.update_password("staff", "tmp")\n'
                    "    assert check_saved()\n"
                    "    request.addfinalizer(_restore)\n"
                    "def test_smoke() -> None:\n"
                    "    pass\n"
                ),
            },
            False,
            "password",
        ),
        (
            {
                ".github/workflows/e2e.yml": HOSTED_CLEAN_WORKFLOW,
                "e2e/multiline-role-click.spec.ts": (
                    'import { test } from "@playwright/test";\n'
                    'test("multiline role click", async ({ page }) => {\n'
                    '  await page.getByRole("button", {\n'
                    '    name: "Revoke all sessions",\n'
                    "  }).click();\n"
                    "});\n"
                ),
            },
            False,
            "session",
        ),
        (
            {
                ".github/workflows/e2e.yml": HOSTED_CLEAN_WORKFLOW,
                "e2e/locator-var-click.spec.ts": (
                    'import { test } from "@playwright/test";\n'
                    'test("locator variable click", async ({ page }) => {\n'
                    '  const revokeButton = page.getByRole("button", { name: "Revoke all sessions" });\n'
                    "  await revokeButton.click();\n"
                    "});\n"
                ),
            },
            False,
            "session",
        ),
        (
            {
                ".github/workflows/e2e.yml": HOSTED_CLEAN_WORKFLOW,
                "e2e/repeat-admin-in-finally.spec.ts": (
                    'import { test } from "@playwright/test";\n'
                    'test("repeats same role write", async () => {\n'
                    "  try { await checkPage(); }\n"
                    '  catch { await updateRole(id, "admin"); }\n'
                    '  finally { await updateRole(id, "admin"); }\n'
                    "});\n"
                ),
            },
            False,
            "role",
        ),
        (
            {
                ".github/workflows/e2e.yml": HOSTED_CLEAN_WORKFLOW,
                "e2e/test_conditional_finalizer.py": (
                    "def restore_password() -> None:\n"
                    '    auth.update_password("staff", "orig")\n'
                    "def test_cond(request, original_password) -> None:\n"
                    "    if original_password is not None:\n"
                    "        request.addfinalizer(restore_password)\n"
                    '    auth.update_password("staff", "tmp")\n'
                ),
            },
            False,
            "password",
        ),
        (
            {
                ".github/workflows/e2e.yml": HOSTED_CLEAN_WORKFLOW,
                "e2e/test_attr_helper_collision.py": (
                    "def close() -> None:\n"
                    '    auth.update_password("staff", "orig")\n'
                    "def test_collision(request, page) -> None:\n"
                    "    request.addfinalizer(page.close)\n"
                    '    auth.update_password("staff", "tmp")\n'
                ),
            },
            False,
            "password",
        ),
        (
            {
                "playwright.config.ts": (
                    "const port = Number(process.env.E2E_PORT ?? 3000);\n"
                    "export default {\n"
                    '  use: { baseURL: "https://staging.example.test" },\n'
                    "  projects: [\n"
                    '    { name: "local", testDir: "e2e/local", use: { baseURL: `http://127.0.0.1:${port}` } },\n'
                    '    { name: "staging", testDir: "e2e/staging" },\n'
                    "  ],\n"
                    "};\n"
                ),
                "e2e/local/password.spec.ts": (
                    'import { test } from "@playwright/test";\n'
                    'test("local override", async () => { await auth.updatePassword("a", "b"); });\n'
                ),
            },
            True,
            "",
        ),
        (
            {
                "playwright.config.ts": (
                    "const port = Number(process.env.E2E_PORT ?? 3000);\n"
                    "export default {\n"
                    "  use: { baseURL: `http://127.0.0.1:${port}` },\n"
                    "  metadata: { url: process.env.STAGING_REPORT_URL },\n"
                    "};\n"
                ),
                "e2e/password.spec.ts": (
                    'import { test } from "@playwright/test";\n'
                    'test("local", async () => { await auth.updatePassword("a", "b"); });\n'
                ),
            },
            True,
            "",
        ),
        (
            {
                "e2e/products.spec.ts": (
                    'import { test } from "@playwright/test";\n'
                    'test("products local", async () => { await updateRole(id, "admin"); });\n'
                )
            },
            True,
            "",
        ),
        (
            {
                ".github/workflows/e2e.yml": HOSTED_CLEAN_WORKFLOW,
                "e2e/locator-before-try.spec.ts": (
                    'import { test } from "@playwright/test";\n'
                    'test("declares locator before try", async ({ page }) => {\n'
                    '  const revokeButton = page.getByRole("button", { name: "Revoke all sessions" });\n'
                    "  try { await revokeButton.click(); }\n"
                    "  finally { await signInAsStaff(); }\n"
                    "});\n"
                ),
            },
            True,
            "",
        ),
        (
            {
                ".github/workflows/e2e.yml": HOSTED_CLEAN_WORKFLOW,
                "e2e/sibling-button-var.spec.ts": (
                    'import { expect, test } from "@playwright/test";\n'
                    'test("checks visible only", async ({ page }) => {\n'
                    '  const button = page.getByRole("button", { name: "Revoke all sessions" });\n'
                    "  await expect(button).toBeVisible();\n"
                    "});\n"
                    'test("dismisses dialog", async ({ page }) => {\n'
                    '  const button = page.getByRole("button", { name: "Dismiss" });\n'
                    "  await button.click();\n"
                    "});\n"
                ),
            },
            True,
            "",
        ),
        (
            {
                ".github/workflows/e2e.yml": HOSTED_CLEAN_WORKFLOW,
                "e2e/password-strength.spec.ts": (
                    'import { expect, test } from "@playwright/test";\n'
                    'test("checks live password strength", async ({ page }) => {\n'
                    '  await page.getByLabel("New password").fill("weak");\n'
                    '  await expect(page.getByText("Too short")).toBeVisible();\n'
                    "});\n"
                ),
            },
            True,
            "",
        ),
        (
            {
                ".github/workflows/e2e.yml": HOSTED_CLEAN_WORKFLOW,
                "e2e/log-restore-string.spec.ts": (
                    'import { test } from "@playwright/test";\n'
                    'test("logs string in finally", async () => {\n'
                    '  try { await auth.updatePassword("orig", "tmp"); }\n'
                    '  finally { console.log("restorePassword skipped"); }\n'
                    "});\n"
                ),
            },
            False,
            "password",
        ),
        (
            {
                ".github/workflows/e2e.yml": HOSTED_CLEAN_WORKFLOW,
                "e2e/title-reset-password.spec.ts": (
                    'import { expect, test } from "@playwright/test";\n'
                    'test("resetPassword requires verification", async ({ page }) => {\n'
                    '  await expect(page.getByText("Verify")).toBeVisible();\n'
                    "});\n"
                ),
            },
            True,
            "",
        ),
        (
            {
                ".github/workflows/e2e.yml": HOSTED_CLEAN_WORKFLOW,
                "e2e/test_if_branch_finalizer.py": (
                    "def restore_password() -> None:\n"
                    '    auth.update_password("staff", "orig")\n'
                    "def test_branch(request, should_change) -> None:\n"
                    "    if should_change:\n"
                    "        request.addfinalizer(restore_password)\n"
                    '        auth.update_password("staff", "tmp")\n'
                ),
            },
            True,
            "",
        ),
        (
            {
                ".github/workflows/e2e.yml": HOSTED_CLEAN_WORKFLOW,
                "e2e/test_addcleanup_same_args.py": (
                    "import unittest\n"
                    "class StaffCase(unittest.TestCase):\n"
                    "    def test_repeat(self) -> None:\n"
                    '        self.addCleanup(auth.update_password, "staff", "temporary")\n'
                    '        auth.update_password("staff", "temporary")\n'
                ),
            },
            False,
            "password",
        ),
        (
            {
                ".github/workflows/e2e.yml": HOSTED_CLEAN_WORKFLOW,
                "e2e/conftest.py": (
                    "import pytest\n"
                    "def _restore() -> None:\n"
                    '    auth.update_password("staff", "orig")\n'
                    "@pytest.fixture(autouse=True)\n"
                    "def staff_pw(request) -> None:\n"
                    '    auth.update_password("staff", "tmp")\n'
                    "    assert check_saved()\n"
                    "    request.addfinalizer(_restore)\n"
                ),
                "e2e/test_smoke.py": "def test_smoke() -> None:\n    pass\n",
            },
            False,
            "password",
        ),
        (
            {
                ".github/workflows/e2e.yml": HOSTED_CLEAN_WORKFLOW,
                "e2e/test_setup_module.py": (
                    "def setup_module() -> None:\n"
                    '    auth.update_password("staff", "tmp")\n'
                    "    assert check_saved()\n"
                    "def teardown_module() -> None:\n"
                    '    auth.update_password("staff", "orig")\n'
                    "def test_smoke() -> None:\n"
                    "    pass\n"
                ),
            },
            False,
            "password",
        ),
        (
            {
                ".github/workflows/e2e.yml": HOSTED_CLEAN_WORKFLOW,
                "e2e/test_class_yield_fixture.py": (
                    "import pytest\n"
                    "class TestStaff:\n"
                    "    @pytest.fixture(autouse=True)\n"
                    "    def restore_pw(self):\n"
                    "        yield\n"
                    '        auth.update_password("staff", "orig")\n'
                    "    def test_change(self) -> None:\n"
                    '        auth.update_password("staff", "tmp")\n'
                ),
            },
            True,
            "",
        ),
    ],
    ids=[
        "fail-multiline-update-user-password",
        "fail-multiline-update-role",
        "fail-multiline-signout",
        "ok-visibility-check-on-new-password",
        "fail-visibility-check-in-finally-does-not-restore",
        "fail-expect-wrapping-password-write",
        "fail-delete-sessions-in-finally",
        "fail-session-revoke-only-in-finally",
        "ok-aliased-stafftest-aftereach",
        "ok-catch-covered-by-finally",
        "ok-python-comment-and-except-else-finally",
        "fail-python-late-finalizer",
        "fail-python-eager-call-in-finalizer",
        "fail-python-enclosing-if-finalizer-page-close",
        "fail-unittest-setup-mutation-with-only-teardown",
        "ok-pytest-transitive-yield-fixture",
        "ok-class-scoped-restore-helper",
        "ok-nested-finalizer-helper",
        "fail-multiline-update-user-with-nested-call-id",
        "ok-multiline-visible-before-unrelated-click",
        "fail-delete-sessions-then-signin-in-finally",
        "fail-autouse-fixture-late-finalizer",
        "fail-multiline-getbyrole-click",
        "fail-locator-variable-click",
        "fail-catch-and-finally-repeat-same-role-write",
        "fail-conditional-addfinalizer-does-not-cover",
        "fail-page-close-does-not-borrow-module-close",
        "ok-project-loopback-baseurl-overrides-hosted-root",
        "ok-metadata-staging-report-env-stays-local",
        "ok-products-spec-filename-not-hosted",
        "ok-locator-declared-before-try-clicked-in-try",
        "ok-sibling-test-button-var-does-not-taint-visibility",
        "ok-fill-new-password-without-submit-strength-check",
        "fail-console-log-restore-string-in-finally",
        "ok-test-title-resetpassword-read-only",
        "ok-conditional-branch-finalizer-covers-same-branch",
        "fail-addcleanup-repeats-same-password-args",
        "fail-conftest-autouse-late-finalizer",
        "fail-setup-module-mutation-with-only-teardown-module",
        "ok-class-scoped-autouse-yield-fixture",
    ],
)
def test_hosted_e2e_account_precision_round1_cases(
    tmp_path: Path, files: dict[str, str], should_pass: bool, match: str
) -> None:
    root = repo_with_files(tmp_path / "acct-r1", files)
    if should_pass:
        validate_whole_project(root)
    else:
        with pytest.raises(ValueError, match=match):
            validate_whole_project(root)


@pytest.mark.parametrize(
    ("files", "should_pass", "match"), ACCOUNT_R6_CASES, ids=ACCOUNT_R6_IDS
)
def test_hosted_e2e_account_round6_cases(
    tmp_path: Path, files: dict[str, str], should_pass: bool, match: str
) -> None:
    root = repo_with_files(tmp_path / "acct-r6", files)
    if should_pass:
        validate_whole_project(root)
    else:
        with pytest.raises(ValueError, match=match):
            validate_whole_project(root)


@pytest.mark.parametrize(
    ("files", "should_pass", "match"),
    [
        (
            {
                "e2e/password.spec.ts": (
                    'import { test } from "@playwright/test";\n'
                    'import { updatePassword, restorePassword } from "./auth";\n'
                    'test("covered import", async ({ page }) => {\n'
                    '  await page.goto("https://staging.example.test");\n'
                    "  try {\n"
                    '    await updatePassword("staff", "temp");\n'
                    "  } finally {\n"
                    "    await restorePassword();\n"
                    "  }\n"
                    "});\n"
                )
            },
            True,
            "",
        ),
        (
            {
                "cypress/e2e/password.cy.ts": (
                    'it("patches password", () => {\n'
                    '  cy.visit("https://staging.example.test");\n'
                    '  cy.request({ method: "PATCH", url: "/api/users/1/password", body: { password: "x" } });\n'
                    "});\n"
                )
            },
            False,
            "password",
        ),
        (
            {
                "e2e/sessions.spec.ts": (
                    'import { test } from "@playwright/test";\n'
                    'test("bare signout", async ({ page }) => {\n'
                    '  await page.goto("https://staging.example.test");\n'
                    "  await supabase.auth.signOut();\n"
                    "});\n"
                )
            },
            False,
            "session",
        ),
        (
            {
                "e2e/password.spec.ts": (
                    'import { test } from "@playwright/test";\n'
                    'test.afterEach("restore the staff password", restorePassword);\n'
                    'test("changes password", async ({ page }) => {\n'
                    '  await page.goto("https://staging.example.test");\n'
                    '  await auth.updatePassword("staff", "temp");\n'
                    "});\n"
                )
            },
            True,
            "",
        ),
        (
            {
                "e2e/password.spec.ts": (
                    'import { test } from "@playwright/test";\n'
                    'test("restoreState too generic", async ({ page }) => {\n'
                    '  await page.goto("https://staging.example.test");\n'
                    "  try {\n"
                    '    await auth.updatePassword("staff", "temp");\n'
                    "  } finally {\n"
                    "    await restoreState();\n"
                    "  }\n"
                    "});\n"
                )
            },
            False,
            "password",
        ),
        (
            {
                "playwright.config.ts": (
                    'const origin = "https://qa.example.test";\n'
                    "export default { use: { baseURL: origin } };\n"
                ),
                "e2e/password.spec.ts": (
                    'import { test } from "@playwright/test";\n'
                    'test("const origin", async () => { await auth.updatePassword("a", "b"); });\n'
                ),
            },
            False,
            "password",
        ),
        (
            {
                "playwright.config.ts": (
                    "export default {\n"
                    "  projects: [\n"
                    '    { name: "local", testDir: "e2e", use: { baseURL: `http://127.0.0.1:${process.env.E2E_PORT ?? 3000}` } },\n'
                    '    { name: "staging", testDir: "e2e", use: { baseURL: "https://staging.example.test" } },\n'
                    "  ],\n"
                    "};\n"
                ),
                "e2e/password.spec.ts": (
                    'import { test } from "@playwright/test";\n'
                    'test("shared dir", async () => { await auth.updatePassword("a", "b"); });\n'
                ),
            },
            False,
            "password",
        ),
        (
            {
                ".github/workflows/e2e.yml": (
                    "name: e2e\non: push\njobs:\n  e2e:\n    runs-on: ubuntu-latest\n"
                    "    env:\n      E2E_BASE_URL: https://staging.example.test\n"
                    "    steps:\n"
                    "      - run: pytest e2e/\n"
                    "      - if: always()\n"
                    "        run: python3 .hooks/hard-eng.py e2e-cleanup\n"
                ),
                "e2e/conftest.py": (
                    "import pytest\n\n"
                    "@pytest.fixture(autouse=True)\n"
                    "def bad_guard():\n"
                    "    yield\n"
                    '    auth.update_password("staff", "temporary")\n'
                ),
                "e2e/test_ok.py": (
                    "from playwright.sync_api import Page\n\n"
                    "def test_ok(page: Page) -> None:\n"
                    "    try:\n"
                    '        auth.update_password("staff", "temp")\n'
                    "    finally:\n"
                    "        restore_password()\n"
                ),
            },
            False,
            "password",
        ),
        (
            {
                "e2e/test_staff.py": (
                    "import pytest\n"
                    "from playwright.sync_api import Page\n\n"
                    "@pytest.fixture\n"
                    "def guard(browser_name: str):\n"
                    '    if browser_name == "chromium":\n'
                    "        yield\n"
                    "        return\n"
                    "    yield\n"
                    "    restore_password()\n\n"
                    "def test_pw(page: Page, guard) -> None:\n"
                    '    page.goto("https://staging.example.test")\n'
                    '    auth.update_password("staff", "temp")\n'
                )
            },
            False,
            "password",
        ),
        (
            {
                "e2e/test_async.py": (
                    "import unittest\n"
                    "from playwright.async_api import Page\n\n"
                    "class TestStaff(unittest.IsolatedAsyncioTestCase):\n"
                    "    async def asyncTearDown(self) -> None:\n"
                    "        await restore_password()\n\n"
                    "    async def test_pw(self, page: Page) -> None:\n"
                    '        await page.goto("https://staging.example.test")\n'
                    '        await auth.update_password("staff", "temp")\n'
                )
            },
            True,
            "",
        ),
        (
            {
                "e2e/test_staff.py": (
                    "import pytest\n"
                    "from playwright.sync_api import Page\n\n"
                    "def teardown_function() -> None:\n"
                    "    restore_role()\n\n"
                    '@pytest.fixture(scope="module")\n'
                    "def mod_guard(page: Page):\n"
                    '    page.goto("https://staging.example.test")\n'
                    '    update_role("staff", "admin")\n'
                    "    assert True\n"
                )
            },
            False,
            "role",
        ),
        (
            {
                "e2e/test_staff.py": (
                    "import pytest\n"
                    "from playwright.sync_api import Page\n\n"
                    "@pytest.fixture\n"
                    "def staff():\n"
                    "    yield\n"
                    "    restore_password()\n\n"
                    '@pytest.mark.parametrize("staff", ["a", "b"])\n'
                    "def test_pw(page: Page, staff: str) -> None:\n"
                    '    page.goto("https://staging.example.test")\n'
                    '    auth.update_password(staff, "temp")\n'
                )
            },
            False,
            "password",
        ),
    ],
    ids=[
        "ok-import-update-password-and-covered-try",
        "fail-cypress-options-object-password-request",
        "fail-supabase-bare-signout-global-default",
        "ok-two-arg-aftereach-title-and-callback",
        "fail-restore-state-too-generic-for-password",
        "fail-config-const-origin-hosted-baseurl",
        "fail-shared-testdir-local-and-hosted-projects",
        "fail-conftest-bad-guard-beside-self-restoring-test",
        "fail-conditional-yield-return-fixture",
        "ok-isolated-asyncio-testcase-async-teardown",
        "fail-teardown-function-does-not-cover-module-fixture",
        "fail-parametrize-shadows-fixture-name",
    ],
)
def test_hosted_e2e_account_round7_cases(
    tmp_path: Path, files: dict[str, str], should_pass: bool, match: str
) -> None:
    root = repo_with_files(tmp_path / "acct-r7", files)
    if should_pass:
        validate_whole_project(root)
    else:
        with pytest.raises(ValueError, match=match):
            validate_whole_project(root)
