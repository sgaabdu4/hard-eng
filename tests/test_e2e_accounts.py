"""Regression tests for hosted E2E workflow and account-restoration precision."""

from pathlib import Path

import pytest
from e2e_account_cases import WORKFLOW_SCOPE_CASES, WORKFLOW_SCOPE_IDS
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
