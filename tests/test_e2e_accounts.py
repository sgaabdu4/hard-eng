"""Regression tests for hosted E2E workflow and account-restoration precision from review round 1."""

from pathlib import Path

import pytest
from e2e_cleanup_cases import HOSTED_CLEAN_WORKFLOW, hosted_workflow, repo_with_files
from whole_project import validate_whole_project


@pytest.mark.parametrize(
    ("files", "should_pass", "match"),
    [
        (
            {
                "tests/test_unit_fixture.py": (
                    'SPEC = \'import { test } from "@playwright/test";\\n'
                    'test("x", async () => { await auth.updatePassword("a", "b"); });\\n\'\n'
                    'URL = "https://staging.example.test"\n'
                )
            },
            True,
            "",
        ),
        (
            {
                "playwright.staging.config.ts": (
                    'export default { testDir: "e2e/staging", use: { baseURL: "https://staging.example.test" } };\n'
                ),
                "e2e/local/password.spec.ts": (
                    'import { test } from "@playwright/test";\n'
                    'test("local", async () => { await auth.updatePassword("a", "b"); });\n'
                ),
            },
            True,
            "",
        ),
        (
            {
                "playwright.staging.config.ts": (
                    'export default { testDir: "browser-tests/staging", use: { baseURL: "https://staging.example.test" } };\n'
                ),
                "browser-tests/staging/password.spec.ts": (
                    'import { test } from "./fixtures";\n'
                    'test("staging", async () => { await auth.updatePassword("a", "b"); });\n'
                ),
            },
            False,
            "password",
        ),
        (
            {
                "playwright.config.ts": (
                    'const DOCS = "https://docs.example.test";\n'
                    "const port = Number(process.env.E2E_PORT ?? 3000);\n"
                    "export default { metadata: { docs: DOCS }, use: { baseURL: `http://[::1]:${port}` } };\n"
                ),
                "e2e/checkout.spec.ts": (
                    'import { test } from "@playwright/test";\n'
                    'test("mocks stripe", async ({ page }) => {\n'
                    '  await page.route("https://api.stripe.com/**", (r) => r.fulfill({ status: 200 }));\n'
                    '  await auth.updatePassword("a", "b");\n'
                    "});\n"
                ),
            },
            True,
            "",
        ),
        (
            {
                ".github/workflows/e2e.yml": (
                    "name: Staging E2E\n"
                    "on: [workflow_dispatch]\n"
                    "env:\n"
                    "  E2E_BASE_URL: https://staging.example.test\n"
                    "jobs:\n"
                    "  staging-e2e:\n"
                    "    runs-on: ubuntu-latest\n"
                    "    steps:\n"
                    "      - run: npx playwright test\n"
                )
            },
            False,
            "e2e-cleanup",
        ),
        (
            {
                ".github/workflows/e2e.yml": hosted_workflow(
                    "      - if: ${{ always() && success() }}\n"
                    "        run: python3 .hooks/hard-eng.py e2e-cleanup\n"
                )
            },
            False,
            "always",
        ),
        (
            {
                ".github/workflows/e2e.yml": hosted_workflow(
                    "      - if: always()\n"
                    "        run: |\n"
                    "          # python3 .hooks/hard-eng.py e2e-cleanup\n"
                    '          echo "python3 .hooks/hard-eng.py e2e-cleanup"\n'
                )
            },
            False,
            "e2e-cleanup",
        ),
        (
            {
                ".github/workflows/e2e.yml": (
                    "name: Staging E2E\n"
                    "on: [workflow_dispatch]\n"
                    "jobs:\n"
                    "  staging-e2e:\n"
                    "    runs-on: ubuntu-latest\n"
                    "    env:\n"
                    "      E2E_BASE_URL: https://staging.example.test\n"
                    "    steps:\n"
                    "      - if: always()\n"
                    "        run: python3 .hooks/hard-eng.py e2e-cleanup\n"
                    "      - run: npx playwright test\n"
                )
            },
            False,
            "e2e-cleanup",
        ),
        (
            {
                ".github/workflows/e2e.yml": (
                    "name: Staging E2E\n"
                    "on: [workflow_dispatch]\n"
                    "jobs:\n"
                    "  staging-e2e:\n"
                    "    runs-on: ubuntu-latest\n"
                    "    strategy:\n"
                    "      matrix:\n"
                    "        shard: [1, 2]\n"
                    "    env:\n"
                    "      E2E_BASE_URL: https://staging.example.test\n"
                    "      HARD_ENG_E2E_RUN_ID: ${{ github.run_id }}-${{ matrix.shard }}\n"
                    "    steps:\n"
                    "      - run: npx playwright test\n"
                    "  cleanup:\n"
                    "    needs: staging-e2e\n"
                    "    if: always()\n"
                    "    runs-on: ubuntu-latest\n"
                    "    steps:\n"
                    "      - run: python3 .hooks/hard-eng.py e2e-cleanup\n"
                )
            },
            False,
            "e2e-cleanup",
        ),
        (
            {
                ".github/workflows/e2e.yml": (
                    "name: Staging E2E\n"
                    "on: [workflow_dispatch]\n"
                    "jobs:\n"
                    "  staging-e2e:\n"
                    "    runs-on: ubuntu-latest\n"
                    "    strategy:\n"
                    "      matrix:\n"
                    "        shard: [1, 2]\n"
                    "    env:\n"
                    "      E2E_BASE_URL: https://staging.example.test\n"
                    "      HARD_ENG_E2E_RUN_ID: ${{ github.run_id }}-${{ matrix.shard }}\n"
                    "    steps:\n"
                    "      - run: npx playwright test\n"
                    "  cleanup:\n"
                    "    needs: staging-e2e\n"
                    "    if: always()\n"
                    "    runs-on: ubuntu-latest\n"
                    "    steps:\n"
                    '      - run: for shard in 1 2; do python3 .hooks/hard-eng.py e2e-cleanup --run-id "${{ github.run_id }}-${shard}"; done\n'
                )
            },
            True,
            "",
        ),
        (
            {
                ".github/workflows/e2e.yml": (
                    "name: Mixed E2E\n"
                    "on: [pull_request]\n"
                    "env:\n"
                    "  E2E_BASE_URL: https://staging.example.test\n"
                    "jobs:\n"
                    "  local-e2e:\n"
                    "    runs-on: ubuntu-latest\n"
                    "    steps:\n"
                    "      - uses: actions/checkout@v4\n"
                    "      - run: npx playwright test\n"
                    "        env:\n"
                    "          E2E_BASE_URL: http://localhost:3000\n"
                )
            },
            True,
            "",
        ),
        (
            {
                ".github/workflows/e2e.yml": (
                    "name: Staging E2E\n"
                    "on: [workflow_dispatch]\n"
                    "jobs:\n"
                    "  staging-e2e:\n"
                    "    runs-on: ubuntu-latest\n"
                    "    env:\n"
                    "      E2E_BASE_URL: https://staging.example.test\n"
                    "    steps:\n"
                    "      - run: npx playwright test e2e/staging\n"
                    "      - if: always()\n"
                    "        run: python3 .hooks/hard-eng.py e2e-cleanup\n"
                ),
                "e2e/staging/smoke.spec.ts": 'import { test } from "@playwright/test";\ntest("ok", async () => {});\n',
                "e2e/local/password.spec.ts": (
                    'import { test } from "@playwright/test";\n'
                    'test("local", async () => { await auth.updatePassword("a", "b"); });\n'
                ),
            },
            True,
            "",
        ),
        (
            {
                ".github/workflows/e2e.yml": (
                    "name: Staff E2E\n"
                    "on: [workflow_dispatch]\n"
                    "jobs:\n"
                    "  staff-e2e:\n"
                    "    runs-on: ubuntu-latest\n"
                    "    defaults:\n"
                    "      run:\n"
                    "        working-directory: apps/staff\n"
                    "    env:\n"
                    "      E2E_BASE_URL: https://staging.example.test\n"
                    "    steps:\n"
                    "      - run: npx playwright test --config playwright.config.ts\n"
                    "      - if: always()\n"
                    "        run: python3 .hooks/hard-eng.py e2e-cleanup\n"
                ),
                "apps/staff/playwright.config.ts": 'export default { testDir: "e2e" };\n',
                "apps/local/e2e/password.spec.ts": (
                    'import { test } from "@playwright/test";\n'
                    'test("local", async () => { await auth.updatePassword("a", "b"); });\n'
                ),
            },
            True,
            "",
        ),
        (
            {
                ".github/workflows/e2e.yml": (
                    "name: Staff E2E\n"
                    "on: [workflow_dispatch]\n"
                    "jobs:\n"
                    "  staff-e2e:\n"
                    "    runs-on: ubuntu-latest\n"
                    "    defaults:\n"
                    "      run:\n"
                    "        working-directory: apps/staff\n"
                    "    env:\n"
                    "      E2E_BASE_URL: https://staging.example.test\n"
                    "    steps:\n"
                    "      - run: npx playwright test --config playwright.config.ts\n"
                    "      - if: always()\n"
                    "        run: python3 .hooks/hard-eng.py e2e-cleanup\n"
                ),
                "apps/staff/playwright.config.ts": "export default {};\n",
                "apps/local/e2e/password.spec.ts": (
                    'import { test } from "@playwright/test";\n'
                    'test("local", async () => { await auth.updatePassword("a", "b"); });\n'
                ),
            },
            True,
            "",
        ),
        (
            {
                "playwright.config.ts": (
                    "const port = Number(process.env.E2E_PORT ?? 3000);\n"
                    "export default { use: { baseURL: `http://127.0.0.1:${port}` }, metadata: { url: 'https://reports.example.test' } };\n"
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
                "playwright.config.ts": (
                    "const port = Number(process.env.E2E_PORT ?? 3000);\n"
                    "export default {\n"
                    "  metadata: { url: 'https://reports.example.test' },\n"
                    "  use: { baseURL: `http://127.0.0.1:${port}` },\n"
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
                ".github/workflows/e2e.yml": hosted_workflow(
                    "      - if: always()\n"
                    "        run: |\n"
                    '          echo "\n'
                    "          python3 .hooks/hard-eng.py e2e-cleanup\n"
                    '          "\n'
                )
            },
            False,
            "e2e-cleanup",
        ),
        (
            {
                ".github/workflows/e2e.yml": (
                    "name: Staging E2E\n"
                    "on: [workflow_dispatch]\n"
                    "jobs:\n"
                    "  staging-e2e:\n"
                    "    runs-on: ubuntu-latest\n"
                    "    env:\n"
                    "      E2E_BASE_URL: https://staging.example.test\n"
                    "    steps:\n"
                    "      - run: npx playwright install --with-deps chromium\n"
                    "      - if: always()\n"
                    "        run: python3 .hooks/hard-eng.py e2e-cleanup\n"
                    "      - run: npm test\n"
                )
            },
            False,
            "e2e-cleanup",
        ),
    ],
    ids=[
        "ok-python-unit-test-with-fixture-strings",
        "ok-local-spec-outside-staging-testdir",
        "fail-custom-fixture-spec-inside-staging-testdir",
        "ok-ipv6-loopback-and-mocked-external-route",
        "fail-workflow-level-env-staging-without-cleanup",
        "fail-always-and-success-condition",
        "fail-commented-or-echoed-cleanup",
        "fail-cleanup-before-tests",
        "fail-downstream-cleanup-misses-shard-run-id",
        "ok-downstream-cleanup-carries-shard-run-id",
        "ok-step-env-overrides-workflow-staging-url",
        "ok-workflow-cli-dir-scopes-hosted-specs",
        "ok-monorepo-working-directory-scopes-hosted-config",
        "ok-monorepo-default-testdir-scopes-to-config-dir",
        "ok-same-line-loopback-baseurl-and-metadata-url",
        "ok-local-config-metadata-url-stays-local",
        "fail-multiline-echo-cleanup-command",
        "fail-cleanup-after-playwright-install-before-npm-test",
    ],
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
