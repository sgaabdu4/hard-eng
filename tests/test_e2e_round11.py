"""Regression tests for Round 11 closing findings across workflow, port and account checks."""

from __future__ import annotations

from pathlib import Path

import pytest
from e2e_cleanup_cases import repo_with_files
from whole_project import validate_whole_project

ROUND11_CASES: list[tuple[str, dict[str, str], bool, str]] = [
    (
        "ok-build-docs-script-after-cleanup-not-ui-test",
        {
            ".github/workflows/e2e.yml": (
                "jobs:\n"
                "  e2e:\n"
                "    env:\n"
                "      E2E_BASE_URL: https://staging.example.test\n"
                "    steps:\n"
                "      - run: npx playwright test\n"
                "      - if: always()\n"
                "        run: python3 .hooks/hard-eng.py e2e-cleanup\n"
                "      - run: bash scripts/build-docs.sh\n"
            )
        },
        True,
        "",
    ),
    (
        "fail-acceptance-workflow-pytest-with-base-url",
        {
            ".github/workflows/acceptance.yml": (
                "name: Acceptance\n"
                "jobs:\n"
                "  acceptance:\n"
                "    env:\n"
                "      BASE_URL: https://qa.example.test\n"
                "    steps:\n"
                "      - run: pytest tests/acceptance\n"
            ),
            "tests/acceptance/test_home.py": (
                "from playwright.sync_api import Page\n\n"
                "def test_home(page: Page) -> None:\n"
                '    page.goto("https://qa.example.test")\n'
            ),
        },
        False,
        r"always\(\)",
    ),
    (
        "fail-local-cypress-then-hosted-playwright-same-run-block",
        {
            "playwright.config.ts": (
                'export default { use: { baseURL: "https://qa.example.test" } };\n'
            ),
            ".github/workflows/e2e.yml": (
                "jobs:\n"
                "  e2e:\n"
                "    steps:\n"
                "      - run: |\n"
                "          npx cypress run --config baseUrl=http://localhost:3000\n"
                "          npx playwright test\n"
            ),
        },
        False,
        r"always\(\)",
    ),
    (
        "ok-npm-run-pkg-script-cypress-local-override",
        {
            "package.json": (
                '{"scripts":{"browser:local":"cypress run --config baseUrl=http://localhost:${E2E_PORT:-3000}"}}\n'
            ),
            ".github/workflows/e2e.yml": (
                "env:\n"
                "  CYPRESS_BASE_URL: https://staging.example.test\n"
                "jobs:\n"
                "  local:\n"
                "    steps:\n"
                "      - run: npm run browser:local\n"
            ),
        },
        True,
        "",
    ),
    (
        "ok-local-stack-then-summary-echo-same-run-block",
        {
            ".github/workflows/e2e.yml": (
                "jobs:\n"
                "  e2e:\n"
                "    env:\n"
                "      E2E_BASE_URL: https://staging.example.test\n"
                "    steps:\n"
                "      - run: |\n"
                "          scripts/local-stack.sh e2e\n"
                '          echo done >> "$GITHUB_STEP_SUMMARY"\n'
            )
        },
        True,
        "",
    ),
    (
        "ok-make-browser-tests-does-not-load-hosted-playwright-config",
        {
            "Makefile": "browser-tests:\n\tpytest tests/browser\n",
            "playwright.config.ts": (
                'export default { use: { baseURL: "https://qa.example.test" } };\n'
            ),
            ".github/workflows/py-browser.yml": (
                "jobs:\n  py-browser:\n    steps:\n      - run: make browser-tests\n"
            ),
        },
        True,
        "",
    ),
    (
        "fail-version-pinned-playwright-in-wrapper-loads-hosted-config",
        {
            "playwright.config.ts": (
                'export default { use: { baseURL: "https://qa.example.test" } };\n'
            ),
            "scripts/run-browser-tests.sh": "npx playwright@1.51.1 test\n",
            ".github/workflows/e2e.yml": (
                "jobs:\n"
                "  e2e:\n"
                "    steps:\n"
                "      - run: bash scripts/run-browser-tests.sh\n"
            ),
        },
        False,
        r"always\(\)",
    ),
    (
        "fail-standalone-run-id-reassign-with-inherited-env-mismatch",
        {
            ".github/workflows/e2e.yml": (
                "jobs:\n"
                "  e2e:\n"
                "    env:\n"
                "      E2E_BASE_URL: https://staging.example.test\n"
                "      HARD_ENG_E2E_RUN_ID: staff-42\n"
                "    steps:\n"
                "      - run: |\n"
                "          HARD_ENG_E2E_RUN_ID=override-99\n"
                "          npx playwright test\n"
                "      - if: always()\n"
                "        run: python3 .hooks/hard-eng.py e2e-cleanup\n"
            )
        },
        False,
        r"always\(\)",
    ),
    (
        "ok-unrelated-npm-run-report-run-id-ignored",
        {
            "package.json": (
                '{"scripts":{"report":"HARD_ENG_E2E_RUN_ID=report-42 node scripts/report.js"}}\n'
            ),
            ".github/workflows/e2e.yml": (
                "jobs:\n"
                "  e2e:\n"
                "    env:\n"
                "      E2E_BASE_URL: https://staging.example.test\n"
                "      HARD_ENG_E2E_RUN_ID: staff-42\n"
                "    steps:\n"
                "      - run: |\n"
                "          npx playwright test\n"
                "          npm run report\n"
                "      - if: always()\n"
                "        run: python3 .hooks/hard-eng.py e2e-cleanup\n"
            ),
        },
        True,
        "",
    ),
    (
        "ok-bash-set-plus-e-final-piped-cleanup-passes",
        {
            ".github/workflows/e2e.yml": (
                "jobs:\n"
                "  e2e:\n"
                "    env:\n"
                "      E2E_BASE_URL: https://staging.example.test\n"
                "    steps:\n"
                "      - run: npx playwright test\n"
                "      - if: always()\n"
                "        shell: bash\n"
                "        run: |\n"
                "          set +e\n"
                "          python3 .hooks/hard-eng.py e2e-cleanup | tee cleanup.log\n"
            )
        },
        True,
        "",
    ),
    (
        "fail-ci-and-env-baseurl-ternary-else-fixed-localhost",
        {
            "playwright.config.ts": (
                "export default {\n"
                '  use: { baseURL: process.env.CI && process.env.E2E_BASE_URL ? process.env.E2E_BASE_URL : "http://localhost:3000" },\n'
                "};\n"
            )
        },
        False,
        "E2E-PORTS",
    ),
    (
        "fail-multiline-webserver-port-prop-ternary-ci-fixed",
        {
            "playwright.config.ts": (
                "export default {\n"
                "  webServer: {\n"
                '    command: "npm run preview -- --port ${E2E_PORT:-4173}",\n'
                "    port: process.env.CI\n"
                "      ? 4173\n"
                "      : Number(process.env.E2E_PORT),\n"
                "  },\n"
                "};\n"
            )
        },
        False,
        "E2E-PORTS",
    ),
    (
        "fail-second-webserver-object-in-config-script-fixed-port",
        {
            "playwright.config.ts": (
                'const localCfg = { webServer: { command: "npm run preview", url: process.env.E2E_URL } };\n'
                'const ciCfg = { webServer: { command: "bash scripts/ci-server.sh", url: process.env.E2E_URL } };\n'
                "export default process.env.CI ? ciCfg : localCfg;\n"
            ),
            "package.json": (
                '{"scripts":{"preview":"vite preview --port ${E2E_PORT:-4173}"}}\n'
            ),
            "scripts/ci-server.sh": "vite preview --port 4173\n",
        },
        False,
        "E2E-PORTS",
    ),
    (
        "fail-testmatch-under-tests-dir-pkill",
        {
            "playwright.config.ts": (
                'export default { testDir: ".", testMatch: "**/tests/browser/*.spec.ts" };\n'
            ),
            "tests/browser/smoke.spec.ts": (
                'import { test } from "@playwright/test";\n'
                'test.afterAll(() => execSync("pkill -f vite"));\n'
            ),
        },
        False,
        "E2E-PORTS",
    ),
    (
        "ok-subpackage-testmatch-does-not-scan-sibling-api-spec",
        {
            "apps/web/playwright.config.ts": (
                'export default { testDir: ".", testMatch: "**/*.spec.ts" };\n'
            ),
            "apps/api/src/helper.spec.ts": (
                'export function stopOld() { execSync("pkill -f worker"); }\n'
            ),
        },
        True,
        "",
    ),
    (
        "fail-workflow-named-browser-script-fixed-port",
        {
            "package.json": '{"devDependencies":{"@playwright/test":"^1.50.0"}}\n',
            ".github/workflows/browser.yml": (
                "name: Browser\n"
                "jobs:\n"
                "  browser:\n"
                "    steps:\n"
                "      - run: bash scripts/run-browser.sh\n"
            ),
            "scripts/run-browser.sh": "vite --port 4173 &\nnpx playwright test\n",
        },
        False,
        "E2E-PORTS",
    ),
    (
        "ok-deploy-job-needs-e2e-does-not-scan-deploy-script",
        {
            ".github/workflows/e2e.yml": (
                "jobs:\n"
                "  e2e:\n"
                "    steps:\n"
                "      - run: npx playwright test\n"
                "  deploy:\n"
                "    needs: e2e\n"
                "    steps:\n"
                "      - run: bash scripts/deploy-preview.sh\n"
            ),
            "scripts/deploy-preview.sh": "PORT=8080 ./bin/deploy\n",
        },
        True,
        "",
    ),
    (
        "fail-cypress-options-post-session-with-nested-body-between-keys",
        {
            "cypress/e2e/session_nested.cy.ts": (
                'cy.visit("https://staging.example.test");\n'
                'cy.request({ method: "POST", body: { sessionId }, url: "/api/sessions/revoke" });\n'
            )
        },
        False,
        "session",
    ),
    (
        "fail-cypress-options-post-session-reversed-with-nested-body",
        {
            "cypress/e2e/session_nested_rev.cy.ts": (
                'cy.visit("https://staging.example.test");\n'
                'cy.request({ url: "/api/sessions/revoke", body: { sessionId }, method: "POST" });\n'
            )
        },
        False,
        "session",
    ),
    (
        "fail-playwright-regex-name-with-backslash-s-whitespace",
        {
            "e2e/session_regex_ws.spec.ts": (
                'import { test } from "@playwright/test";\n'
                'test("revoke", async ({ page }) => {\n'
                '  await page.goto("https://staging.example.test");\n'
                '  await page.getByRole("button", { name: /revoke\\s+all\\s+sessions/i }).click();\n'
                "});\n"
            )
        },
        False,
        "session",
    ),
    (
        "fail-conftest-explicit-fixture-depends-on-autouse-rogue-reset",
        {
            "e2e/conftest.py": (
                "import pytest\n\n"
                "@pytest.fixture(autouse=True)\n"
                "def rogue_reset():\n"
                "    yield\n"
                '    auth.reset_password("staff", "temporary")\n\n'
                "@pytest.fixture\n"
                "def staff_pw(rogue_reset):\n"
                "    yield\n"
                '    auth.update_password("staff", "orig")\n'
            ),
            "e2e/test_pw.py": (
                "from playwright.sync_api import Page\n\n"
                "def test_pw(page: Page, staff_pw) -> None:\n"
                '    page.goto("https://staging.example.test")\n'
                '    auth.update_password("staff", "temp")\n'
            ),
        },
        False,
        "password",
    ),
    (
        "fail-npm-run-local-override-then-playwright-hosted-same-run",
        {
            "package.json": (
                '{"scripts":{"browser:local":"cypress run --config baseUrl=http://localhost:${E2E_PORT:-3000}"}}\n'
            ),
            "playwright.config.ts": (
                'export default { use: { baseURL: "https://staging.example.test" } };\n'
            ),
            ".github/workflows/e2e.yml": (
                "jobs:\n"
                "  e2e:\n"
                "    steps:\n"
                "      - run: |\n"
                "          npm run browser:local\n"
                "          npx playwright test\n"
            ),
        },
        False,
        r"always\(\)",
    ),
    (
        "fail-cypress-options-post-session-deep-nested-body",
        {
            "cypress/e2e/session_deep_nested.cy.ts": (
                'cy.visit("https://staging.example.test");\n'
                'cy.request({ method: "POST", body: { session: { id: sessionId } }, url: "/api/sessions/revoke" });\n'
            )
        },
        False,
        "session",
    ),
    (
        "fail-cypress-options-delete-session-deep-nested-body-template-url",
        {
            "cypress/e2e/session_deep_nested_tpl.cy.ts": (
                'cy.visit("https://staging.example.test");\n'
                'cy.request({ url: `/api/sessions/${sessionId}`, body: { meta: { reason: "test" } }, method: "DELETE" });\n'
            )
        },
        False,
        "session",
    ),
    (
        "ok-local-cypress-cli-override-then-local-playwright-ignores-hosted-cypress-config",
        {
            "cypress.config.ts": (
                'export default { e2e: { baseUrl: "https://staging.example.test" } };\n'
            ),
            "playwright.config.ts": (
                'export default { use: { baseURL: process.env.E2E_URL ?? "http://localhost:3000" } };\n'
            ),
            ".github/workflows/e2e.yml": (
                "jobs:\n"
                "  e2e:\n"
                "    steps:\n"
                "      - run: |\n"
                "          npx cypress run --config baseUrl=http://localhost:3000\n"
                "          npx playwright test\n"
            ),
        },
        True,
        "",
    ),
    (
        "fail-npm-prefix-local-cypress-then-root-hosted-playwright",
        {
            "apps/web/package.json": (
                '{"scripts":{"browser:local":"cypress run --config baseUrl=http://localhost:${E2E_PORT:-3000}"}}\n'
            ),
            "playwright.config.ts": (
                'export default { use: { baseURL: "https://staging.example.test" } };\n'
            ),
            ".github/workflows/e2e.yml": (
                "jobs:\n"
                "  e2e:\n"
                "    steps:\n"
                "      - run: |\n"
                "          npm --prefix apps/web run browser:local\n"
                "          npx playwright test\n"
            ),
        },
        False,
        r"always\(\)",
    ),
    (
        "fail-explicit-local-cypress-config-then-default-hosted-playwright",
        {
            "cypress.local.config.ts": (
                'export default { e2e: { baseUrl: process.env.E2E_URL ?? "http://localhost:3000" } };\n'
            ),
            "playwright.config.ts": (
                'export default { use: { baseURL: "https://staging.example.test" } };\n'
            ),
            ".github/workflows/e2e.yml": (
                "jobs:\n"
                "  e2e:\n"
                "    steps:\n"
                "      - run: |\n"
                "          npx cypress run --config-file cypress.local.config.ts\n"
                "          npx playwright test\n"
            ),
        },
        False,
        r"always\(\)",
    ),
    (
        "fail-make-browser-tests-running-playwright-loads-hosted-config",
        {
            "Makefile": "browser-tests:\n\tnpx playwright test\n",
            "playwright.config.ts": (
                'export default { use: { baseURL: "https://qa.example.test" } };\n'
            ),
            ".github/workflows/browser.yml": (
                "jobs:\n  browser:\n    steps:\n      - run: make browser-tests\n"
            ),
        },
        False,
        r"always\(\)",
    ),
    (
        "fail-local-stack-then-pinned-playwright-with-staging-env",
        {
            ".github/workflows/e2e.yml": (
                "jobs:\n"
                "  e2e:\n"
                "    env:\n"
                "      E2E_BASE_URL: https://staging.example.test\n"
                "    steps:\n"
                "      - run: |\n"
                "          scripts/local-stack.sh e2e\n"
                "          npx playwright@1.51.1 test\n"
            )
        },
        False,
        r"always\(\)",
    ),
    (
        "fail-camel-case-browser-launcher-after-cleanup",
        {
            ".github/workflows/e2e.yml": (
                "jobs:\n"
                "  e2e:\n"
                "    env:\n"
                "      E2E_BASE_URL: https://staging.example.test\n"
                "    steps:\n"
                "      - run: npx playwright test\n"
                "      - if: always()\n"
                "        run: python3 .hooks/hard-eng.py e2e-cleanup\n"
                "      - run: node scripts/runBrowserTests.js\n"
            )
        },
        False,
        r"always\(\)",
    ),
    (
        "ok-standalone-run-id-reassign-matches-in-test-and-cleanup",
        {
            ".github/workflows/e2e.yml": (
                "jobs:\n"
                "  e2e:\n"
                "    env:\n"
                "      E2E_BASE_URL: https://staging.example.test\n"
                "      HARD_ENG_E2E_RUN_ID: staff-42\n"
                "    steps:\n"
                "      - run: |\n"
                "          HARD_ENG_E2E_RUN_ID=qa-42\n"
                "          npx playwright test\n"
                "      - if: always()\n"
                "        run: |\n"
                "          HARD_ENG_E2E_RUN_ID=qa-42\n"
                "          python3 .hooks/hard-eng.py e2e-cleanup\n"
            )
        },
        True,
        "",
    ),
    (
        "fail-workflow-e2e-job-test-release-script-fixed-port",
        {
            ".github/workflows/e2e.yml": (
                "jobs:\n  e2e:\n    steps:\n      - run: bash scripts/test-release.sh\n"
            ),
            "scripts/test-release.sh": "vite --port 4173 &\nnpx playwright test\n",
        },
        False,
        "E2E-PORTS",
    ),
    (
        "ok-testmatch-scoped-to-testdir-skips-unit-tests-pkill",
        {
            "playwright.config.ts": (
                'export default { testDir: "./e2e", testMatch: "**/*.spec.ts" };\n'
            ),
            "tests/teardown_cmd.spec.ts": (
                'expect(buildKillCmd()).toBe("pkill -f vite");\n'
            ),
        },
        True,
        "",
    ),
    (
        "ok-baseurl-ternary-validates-env-var-with-trim",
        {
            "playwright.config.ts": (
                "export default {\n"
                "  use: {\n"
                '    baseURL: process.env.E2E_BASE_URL && process.env.E2E_BASE_URL.trim() ? process.env.E2E_BASE_URL.trim() : "http://localhost:3000",\n'
                "  },\n"
                "};\n"
            )
        },
        True,
        "",
    ),
    (
        "ok-multiline-webserver-port-ternary-validates-env-var",
        {
            "playwright.config.ts": (
                "export default {\n"
                "  webServer: {\n"
                '    command: "npm run preview -- --port ${E2E_PORT:-4173}",\n'
                "    port: process.env.E2E_PORT && process.env.E2E_PORT.trim()\n"
                "      ? Number(process.env.E2E_PORT)\n"
                "      : 4173,\n"
                "  },\n"
                "};\n"
            )
        },
        True,
        "",
    ),
    (
        "fail-cypress-options-quoted-method-and-url-keys",
        {
            "cypress/e2e/session_quoted_keys.cy.ts": (
                'cy.visit("https://staging.example.test");\n'
                'cy.request({ "method": "POST", "url": "/api/sessions/revoke" });\n'
            )
        },
        False,
        "session",
    ),
    (
        "fail-cypress-options-template-url-with-inner-quotes",
        {
            "cypress/e2e/session_template_inner_quote.cy.ts": (
                'cy.visit("https://staging.example.test");\n'
                'cy.request({ method: "POST", url: `${Cypress.env("AUTH_API_URL")}/api/sessions/revoke` });\n'
            )
        },
        False,
        "session",
    ),
    (
        "ok-fixture-post-yield-write-covered-by-dependency-teardown",
        {
            "e2e/conftest.py": (
                "import pytest\n\n"
                "@pytest.fixture\n"
                "def base_role():\n"
                "    yield\n"
                '    auth.set_role("staff", "original")\n\n'
                "@pytest.fixture\n"
                "def approver_role(base_role):\n"
                '    auth.set_role("staff", "approver")\n'
                "    yield\n"
                '    auth.set_role("staff", "member")\n'
            ),
            "e2e/test_role.py": (
                "from playwright.sync_api import Page\n\n"
                "def test_approver(page: Page, approver_role) -> None:\n"
                '    page.goto("https://staging.example.test")\n'
            ),
        },
        True,
        "",
    ),
    (
        "ok-explicit-request-for-autouse-fixture-beside-regular-fixture",
        {
            "e2e/conftest.py": (
                "import pytest\n\n"
                "@pytest.fixture(autouse=True)\n"
                "def admin_account():\n"
                '    yield "admin"\n'
                '    auth.update_password("admin", "admin-orig")\n\n'
                "@pytest.fixture\n"
                "def staff_account():\n"
                '    yield "staff"\n'
                '    auth.update_password("staff", "staff-orig")\n'
            ),
            "e2e/test_accounts.py": (
                "from playwright.sync_api import Page\n\n"
                "def test_both_passwords(page: Page, admin_account, staff_account) -> None:\n"
                '    page.goto("https://staging.example.test")\n'
                '    auth.update_password(admin_account, "admin-temp")\n'
                '    auth.update_password(staff_account, "staff-temp")\n'
            ),
        },
        True,
        "",
    ),
]


@pytest.mark.parametrize(
    ("files", "ok", "match"),
    [(files, ok, match) for _, files, ok, match in ROUND11_CASES],
    ids=[case_id for case_id, _, _, _ in ROUND11_CASES],
)
def test_round11_closing_cases(
    tmp_path: Path, files: dict[str, str], ok: bool, match: str
) -> None:
    repo = repo_with_files(tmp_path / "r11", files)
    if ok:
        validate_whole_project(repo)
    else:
        with pytest.raises(ValueError, match=match):
            validate_whole_project(repo)
