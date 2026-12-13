"""Regression tests for Round 8 review findings across workflow, port and account checks."""

from __future__ import annotations

from pathlib import Path

import pytest
from e2e_cleanup_cases import repo_with_files
from whole_project import validate_whole_project


def _check_case(
    tmp_path: Path, sub: str, files: dict[str, str], ok: bool, match: str
) -> None:
    repo = repo_with_files(tmp_path / sub, files)
    if ok:
        validate_whole_project(repo)
    else:
        with pytest.raises(ValueError, match=match):
            validate_whole_project(repo)


@pytest.mark.parametrize(
    ("files", "ok", "match"),
    [
        (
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
                    "      - run: bash scripts/run-browser-tests.sh\n"
                )
            },
            False,
            r"always\(\)",
        ),
        (
            {
                ".github/workflows/e2e.yml": (
                    "jobs:\n"
                    "  e2e:\n"
                    "    env:\n"
                    "      E2E_BASE_URL: https://staging.example.test\n"
                    "    steps:\n"
                    "      - run: npx playwright test\n"
                    "  cleanup:\n"
                    "    needs: e2e\n"
                    "    if: always()\n"
                    "    env:\n"
                    "      E2E_BASE_URL: https://staging.example.test\n"
                    "    steps:\n"
                    "      - uses: actions/checkout@v4\n"
                    "      - run: uv sync\n"
                    "      - if: always()\n"
                    "        run: python3 .hooks/hard-eng.py e2e-cleanup\n"
                    '      - run: echo done >> "$GITHUB_STEP_SUMMARY"\n'
                )
            },
            True,
            "",
        ),
        (
            {
                ".github/workflows/e2e.yml": (
                    "jobs:\n"
                    "  e2e:\n"
                    "    env:\n"
                    "      E2E_BASE_URL: https://staging.example.test\n"
                    "    steps:\n"
                    "      - run: |\n"
                    "          scripts/local-stack.sh e2e\n"
                    "          npx playwright test\n"
                )
            },
            False,
            r"always\(\)",
        ),
        (
            {
                ".github/workflows/browser.yml": (
                    "name: Browser tests\n"
                    "jobs:\n"
                    "  browser:\n"
                    "    env:\n"
                    "      BASE_URL: https://qa.example.test\n"
                    "    steps:\n"
                    "      - run: pytest tests/browser\n"
                ),
                "tests/browser/test_home.py": (
                    "from playwright.sync_api import Page\n\n"
                    "def test_home(page: Page) -> None:\n"
                    '    page.goto("https://qa.example.test")\n'
                ),
            },
            False,
            r"always\(\)",
        ),
        (
            {
                "playwright.config.ts": (
                    'export default { use: { baseURL: "https://qa.example.test" } };\n'
                ),
                ".github/workflows/e2e.yml": (
                    "jobs:\n"
                    "  e2e:\n"
                    "    env:\n"
                    "      APP_URL: http://localhost:3000\n"
                    "    steps:\n"
                    "      - run: npx playwright test\n"
                ),
            },
            False,
            r"always\(\)",
        ),
        (
            {
                ".github/workflows/e2e.yml": (
                    "env:\n"
                    "  CYPRESS_BASE_URL: https://staging.example.test\n"
                    "jobs:\n"
                    "  local:\n"
                    "    steps:\n"
                    "      - run: npx cypress run --config baseUrl=http://localhost:3000\n"
                )
            },
            True,
            "",
        ),
        (
            {
                "playwright.config.ts": (
                    'export default { use: { baseURL: "https://qa.example.test" } };\n'
                ),
                ".github/workflows/py-e2e.yml": (
                    "jobs:\n  py-e2e:\n    steps:\n      - run: pytest e2e/\n"
                ),
            },
            True,
            "",
        ),
        (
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
                    "      - run: pytest backend/tests\n"
                    "      - run: python -m unittest discover -s tests\n"
                )
            },
            True,
            "",
        ),
        (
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
                    "      - run: ./scripts/e2e-report.sh\n"
                    "      - run: bash scripts/e2e-report.sh\n"
                )
            },
            True,
            "",
        ),
        (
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
                    "          set +o pipefail\n"
                    "          python3 .hooks/hard-eng.py e2e-cleanup | tee cleanup.log\n"
                )
            },
            False,
            r"always\(\)",
        ),
        (
            {
                ".github/workflows/e2e.yml": (
                    "jobs:\n"
                    "  e2e:\n"
                    "    env:\n"
                    "      E2E_BASE_URL: https://staging.example.test\n"
                    "    steps:\n"
                    "      - run: npx playwright test\n"
                    "      - if: always()\n"
                    "        run: |\n"
                    "          set +e\n"
                    "          python3 .hooks/hard-eng.py e2e-cleanup\n"
                    "          echo done\n"
                )
            },
            False,
            r"always\(\)",
        ),
        (
            {
                "package.json": (
                    '{"scripts":{"browser:qa":"HARD_ENG_E2E_RUN_ID=qa-42 playwright test"}}\n'
                ),
                ".github/workflows/e2e.yml": (
                    "jobs:\n"
                    "  e2e:\n"
                    "    env:\n"
                    "      E2E_BASE_URL: https://staging.example.test\n"
                    "      HARD_ENG_E2E_RUN_ID: staff-42\n"
                    "    steps:\n"
                    "      - run: npm run browser:qa\n"
                    "      - if: always()\n"
                    "        run: python3 .hooks/hard-eng.py e2e-cleanup\n"
                ),
            },
            False,
            r"always\(\)",
        ),
        (
            {
                ".github/workflows/e2e.yml": (
                    "jobs:\n"
                    "  e2e:\n"
                    "    env:\n"
                    "      E2E_BASE_URL: https://staging.example.test\n"
                    "      HARD_ENG_E2E_RUN_ID: staff-42\n"
                    "    steps:\n"
                    "      - run: |\n"
                    "          npx playwright test\n"
                    "          export HARD_ENG_E2E_RUN_ID=report-42\n"
                    "          echo report\n"
                    "      - if: always()\n"
                    "        run: python3 .hooks/hard-eng.py e2e-cleanup\n"
                )
            },
            True,
            "",
        ),
        (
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
                    "      - run: bash scripts/run-smoke.sh\n"
                )
            },
            False,
            r"always\(\)",
        ),
        (
            {
                ".github/workflows/browser.yml": (
                    "name: Browser\n"
                    "jobs:\n"
                    "  browser:\n"
                    "    env:\n"
                    "      BASE_URL: https://qa.example.test\n"
                    "    steps:\n"
                    "      - run: pytest tests/browser\n"
                ),
                "tests/browser/test_home.py": (
                    "from playwright.sync_api import Page\n\n"
                    "def test_home(page: Page) -> None:\n"
                    '    page.goto("https://qa.example.test")\n'
                ),
            },
            False,
            r"always\(\)",
        ),
        (
            {
                "playwright.config.ts": (
                    "export default {\n"
                    '  webServer: { command: "npm run dev", url: process.env.APP_URL },\n'
                    '  use: { baseURL: "https://qa.example.test" },\n'
                    "};\n"
                ),
                ".github/workflows/e2e.yml": (
                    "jobs:\n"
                    "  e2e:\n"
                    "    env:\n"
                    "      APP_URL: http://localhost:3000\n"
                    "    steps:\n"
                    "      - run: npx playwright test\n"
                ),
            },
            False,
            r"always\(\)",
        ),
        (
            {
                ".github/workflows/e2e.yml": (
                    "env:\n"
                    "  CYPRESS_BASE_URL: https://staging.example.test\n"
                    "jobs:\n"
                    "  local:\n"
                    "    steps:\n"
                    "      - run: |\n"
                    "          npm ci\n"
                    "          npx cypress run --config baseUrl=http://localhost:3000\n"
                )
            },
            True,
            "",
        ),
        (
            {
                "playwright.config.ts": (
                    'export default { use: { baseURL: "https://qa.example.test" } };\n'
                ),
                "scripts/run-browser-tests.sh": "pytest tests/browser\n",
                ".github/workflows/py-browser.yml": (
                    "jobs:\n"
                    "  py-browser:\n"
                    "    steps:\n"
                    "      - run: bash scripts/run-browser-tests.sh\n"
                ),
            },
            True,
            "",
        ),
        (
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
                    "      - working-directory: backend\n"
                    "        run: pytest\n"
                )
            },
            True,
            "",
        ),
        (
            {
                "package.json": (
                    '{"scripts":{"browser:qa":"HARD_ENG_E2E_RUN_ID=qa-42 playwright test"}}\n'
                ),
                ".github/workflows/e2e.yml": (
                    "jobs:\n"
                    "  e2e:\n"
                    "    env:\n"
                    "      E2E_BASE_URL: https://staging.example.test\n"
                    "      HARD_ENG_E2E_RUN_ID: staff-42\n"
                    "    steps:\n"
                    "      - run: HARD_ENG_E2E_RUN_ID=staff-42 npm run browser:qa\n"
                    "      - if: always()\n"
                    "        run: python3 .hooks/hard-eng.py e2e-cleanup\n"
                ),
            },
            False,
            r"always\(\)",
        ),
        (
            {
                "playwright.config.ts": (
                    'export default { use: { baseURL: "https://qa.example.test" } };\n'
                ),
                "scripts/run-browser-tests.sh": (
                    "uv run --with pytest-playwright pytest tests/browser\n"
                ),
                ".github/workflows/py-browser.yml": (
                    "jobs:\n"
                    "  py-browser:\n"
                    "    steps:\n"
                    "      - run: bash scripts/run-browser-tests.sh\n"
                ),
            },
            True,
            "",
        ),
    ],
    ids=[
        "fail-shell-wrapper-after-cleanup-when-direct-playwright-ran",
        "ok-downstream-cleanup-with-uv-sync-and-post-summary",
        "fail-local-stack-and-staging-playwright-same-run-block",
        "fail-browser-tests-pytest-with-base-url",
        "fail-loopback-app-url-beside-literal-hosted-playwright-config",
        "ok-cypress-cli-local-override-over-hosted-workflow-env",
        "ok-local-pytest-does-not-inherit-hosted-playwright-config",
        "ok-post-cleanup-backend-pytest-and-unittest",
        "ok-post-cleanup-e2e-report-shell-scripts",
        "fail-bash-set-plus-o-pipefail-before-piped-cleanup",
        "fail-set-plus-e-before-cleanup-followed-by-echo",
        "fail-package-script-inline-run-id-overrides-job-env",
        "ok-post-test-export-run-id-does-not-change-test-id",
        "fail-run-smoke-script-after-cleanup-when-direct-playwright-ran",
        "fail-workflow-named-browser-pytest-with-base-url",
        "fail-app-url-in-webserver-beside-hosted-baseurl",
        "ok-setup-then-cypress-cli-local-override",
        "ok-wrapper-running-pytest-does-not-load-hosted-playwright-config",
        "ok-post-cleanup-bare-pytest-in-backend-working-dir",
        "fail-prefixed-npm-run-overridden-by-pkg-script-run-id",
        "ok-wrapper-running-pytest-playwright-does-not-load-js-config",
    ],
)
def test_round8_workflow_cases(
    tmp_path: Path, files: dict[str, str], ok: bool, match: str
) -> None:
    _check_case(tmp_path, "wf", files, ok, match)


@pytest.mark.parametrize(
    ("files", "ok", "match"),
    [
        (
            {
                "playwright.config.ts": (
                    "export default {\n"
                    '  use: { baseURL: process.env.CI ? process.env.E2E_BASE_URL : "http://localhost:3000" },\n'
                    "};\n"
                )
            },
            False,
            "E2E-PORTS",
        ),
        (
            {
                "playwright.config.ts": (
                    "export default {\n"
                    "  webServer: {\n"
                    '    command: "npm run preview -- --port ${E2E_PORT:-4173}",\n'
                    "    port: process.env.CI ? 4173 : Number(process.env.E2E_PORT),\n"
                    "  },\n"
                    "};\n"
                )
            },
            False,
            "E2E-PORTS",
        ),
        (
            {
                "playwright.config.ts": (
                    "const port = process.env.CI ? 4173 : Number(process.env.E2E_PORT);\n"
                    "export default {\n"
                    "  webServer: {\n"
                    '    command: "npm run preview -- --port ${E2E_PORT:-4173}",\n'
                    "    port,\n"
                    "  },\n"
                    "};\n"
                )
            },
            False,
            "E2E-PORTS",
        ),
        (
            {
                "playwright.config.ts": (
                    "export default {\n"
                    "  webServer: [\n"
                    '    { cwd: "apps/web", command: "npm run preview", url: process.env.WEB_URL },\n'
                    '    { cwd: "apps/api", command: "npm run dev", url: process.env.API_URL },\n'
                    "  ],\n"
                    "};\n"
                ),
                "apps/web/package.json": (
                    '{"scripts":{"preview":"vite preview --port ${E2E_PORT:-4173}","dev":"vite --port 5173"}}\n'
                ),
                "apps/api/package.json": (
                    '{"scripts":{"dev":"uvicorn app:app --port ${API_PORT:-8000}"}}\n'
                ),
            },
            True,
            "",
        ),
        (
            {
                "playwright.config.ts": (
                    "export default {\n"
                    "  webServer: [\n"
                    '    { cwd: "apps/web", command: "npm run preview", url: process.env.WEB_URL },\n'
                    '    { cwd: "apps/api", command: "bash scripts/start-api.sh", url: process.env.API_URL },\n'
                    "  ],\n"
                    "};\n"
                ),
                "apps/web/package.json": (
                    '{"scripts":{"preview":"vite preview --port ${E2E_PORT:-4173}"}}\n'
                ),
                "apps/api/scripts/start-api.sh": "uvicorn app:app --port 8000\n",
            },
            False,
            "E2E-PORTS",
        ),
        (
            {
                "playwright.config.ts": (
                    "export default {\n"
                    "  webServer: {\n"
                    "    command: `bash scripts/start-preview.sh ${mode}`,\n"
                    "    url: process.env.E2E_BASE_URL,\n"
                    "  },\n"
                    "};\n"
                ),
                "scripts/start-preview.sh": "vite preview --port 4173\n",
            },
            False,
            "E2E-PORTS",
        ),
        (
            {
                "playwright.config.ts": (
                    'export default { testDir: ".", testMatch: "**/*.e2e.ts" };\n'
                ),
                "browser/smoke.e2e.ts": (
                    'import { test } from "@playwright/test";\n'
                    'test.afterAll(() => execSync("pkill -f vite"));\n'
                ),
            },
            False,
            "E2E-PORTS",
        ),
        (
            {
                "package.json": '{"devDependencies":{"@playwright/test":"^1.50.0"}}\n',
                ".github/workflows/browser.yml": (
                    "name: Browser tests\n"
                    "jobs:\n"
                    "  browser:\n"
                    "    steps:\n"
                    "      - run: bash scripts/run-browser-tests.sh\n"
                ),
                "scripts/run-browser-tests.sh": (
                    "vite --port 4173 &\nnpx playwright test\n"
                ),
            },
            False,
            "E2E-PORTS",
        ),
        (
            {
                "playwright.config.ts": (
                    "export default {\n"
                    "  webServer: {\n"
                    '    command: "npm run preview -- --port ${E2E_PORT:-4173}",\n'
                    "    port: process.env.CI && process.env.E2E_PORT ? Number(process.env.E2E_PORT) : 4173,\n"
                    "  },\n"
                    "};\n"
                )
            },
            False,
            "E2E-PORTS",
        ),
        (
            {
                "playwright.config.ts": (
                    "export default {\n"
                    "  webServer: {\n"
                    "    command: `bash scripts/start-preview.sh ${process.env.MODE ?? 'preview'}`,\n"
                    "    url: process.env.E2E_BASE_URL,\n"
                    "  },\n"
                    "};\n"
                ),
                "scripts/start-preview.sh": "vite preview --port 4173\n",
            },
            False,
            "E2E-PORTS",
        ),
        (
            {
                "playwright.config.ts": (
                    'export default { testDir: ".", testMatch: "**/browser/*.spec.ts" };\n'
                ),
                "browser/smoke.spec.ts": (
                    'import { test } from "@playwright/test";\n'
                    'test.afterAll(() => execSync("pkill -f vite"));\n'
                ),
            },
            False,
            "E2E-PORTS",
        ),
        (
            {
                "package.json": '{"devDependencies":{"@playwright/test":"^1.50.0"}}\n',
                ".github/workflows/browser.yml": (
                    "name: Browser tests\n"
                    "jobs:\n"
                    "  browser:\n"
                    "    defaults:\n"
                    "      run:\n"
                    "        working-directory: apps/web\n"
                    "    steps:\n"
                    "      - run: bash scripts/run-browser-tests.sh\n"
                ),
                "apps/web/scripts/run-browser-tests.sh": (
                    "vite --port 4173 &\nnpx playwright test\n"
                ),
            },
            False,
            "E2E-PORTS",
        ),
    ],
    ids=[
        "fail-ternary-ci-env-branch-else-fixed-localhost",
        "fail-ternary-ci-fixed-port-prop",
        "fail-ternary-ci-fixed-port-const",
        "ok-multi-webserver-entry-cwd-isolation-pkg-scripts",
        "fail-multi-webserver-second-entry-cwd-script-target",
        "fail-template-literal-webserver-command-script",
        "fail-root-testdir-e2e-named-spec-teardown-pkill",
        "fail-workflow-launched-browser-script-fixed-port",
        "fail-ci-and-env-port-ternary-fallback-fixed",
        "fail-template-literal-with-quoted-default-script",
        "fail-root-testdir-testmatch-spec-teardown-pkill",
        "fail-workflow-job-defaults-working-dir-script",
    ],
)
def test_round8_port_cases(
    tmp_path: Path, files: dict[str, str], ok: bool, match: str
) -> None:
    repo = repo_with_files(tmp_path / "ports", files)
    if ok:
        validate_whole_project(repo)
    else:
        with pytest.raises(ValueError, match=match):
            validate_whole_project(repo)


@pytest.mark.parametrize(
    ("files", "ok", "match"),
    [
        (
            {
                "e2e/test_pw_dict.py": (
                    "from playwright.sync_api import Page\n\n"
                    "def test_pw(page: Page) -> None:\n"
                    '    page.goto("https://staging.example.test")\n'
                    '    supabase.auth.admin.update_user_by_id(staff_id, {"password": temporary})\n'
                )
            },
            False,
            "password",
        ),
        (
            {
                "e2e/test_pw_update_dict.py": (
                    "from playwright.sync_api import Page\n\n"
                    "def test_pw(page: Page) -> None:\n"
                    '    page.goto("https://staging.example.test")\n'
                    '    db.table("users").update({"password": temporary}).eq("id", staff_id).execute()\n'
                )
            },
            False,
            "password",
        ),
        (
            {
                "e2e/test_role_dict.py": (
                    "from playwright.sync_api import Page\n\n"
                    "def test_role(page: Page) -> None:\n"
                    '    page.goto("https://staging.example.test")\n'
                    '    supabase.auth.admin.update_user_by_id(staff_id, {"role": "admin"})\n'
                )
            },
            False,
            "role",
        ),
        (
            {
                "e2e/test_role_update_dict.py": (
                    "from playwright.sync_api import Page\n\n"
                    "def test_role(page: Page) -> None:\n"
                    '    page.goto("https://staging.example.test")\n'
                    '    db.table("profiles").update({"role": "admin"}).eq("id", staff_id).execute()\n'
                )
            },
            False,
            "role",
        ),
        (
            {
                "cypress/e2e/session_post.cy.ts": (
                    'cy.visit("https://staging.example.test");\n'
                    'cy.request({ method: "POST", url: "/api/sessions/revoke" });\n'
                )
            },
            False,
            "session",
        ),
        (
            {
                "cypress/e2e/session_post_rev.cy.ts": (
                    'cy.visit("https://staging.example.test");\n'
                    'cy.request({ url: "/api/sessions/revoke", method: "POST" });\n'
                )
            },
            False,
            "session",
        ),
        (
            {
                "e2e/session_regex_label.spec.ts": (
                    'import { test } from "@playwright/test";\n'
                    'test("revoke", async ({ page }) => {\n'
                    '  await page.goto("https://staging.example.test");\n'
                    '  await page.getByRole("button", { name: /revoke all sessions/i }).click();\n'
                    "});\n"
                )
            },
            False,
            "session",
        ),
        (
            {
                "playwright.config.ts": (
                    'const origin = "https://qa.example.test";\n'
                    "export default {\n"
                    '  projects: [{ name: "staging", testDir: "e2e/staging", use: { baseURL: origin } }],\n'
                    "};\n"
                ),
                "e2e/staging/pw.spec.ts": (
                    'import { test } from "@playwright/test";\n'
                    'test("pw", async ({ page }) => {\n'
                    '  await updatePassword("staff", "temp");\n'
                    "});\n"
                ),
            },
            False,
            "password",
        ),
        (
            {
                "e2e/test_with_yield.py": (
                    "import pytest\n"
                    "from playwright.sync_api import Page\n\n"
                    "@pytest.fixture\n"
                    "def staff_pw():\n"
                    "    with staff_client() as client:\n"
                    "        yield client\n"
                    '        client.restore_password("staff")\n\n'
                    "def test_pw(page: Page, staff_pw) -> None:\n"
                    '    page.goto("https://staging.example.test")\n'
                    '    auth.update_password("staff", "temp")\n'
                )
            },
            True,
            "",
        ),
        (
            {
                "e2e/test_plain_class_teardown.py": (
                    "from playwright.sync_api import Page\n\n"
                    "class TestStaff:\n"
                    "    def tearDown(self) -> None:\n"
                    '        restore_password("staff")\n\n'
                    "    def test_pw(self, page: Page) -> None:\n"
                    '        page.goto("https://staging.example.test")\n'
                    '        auth.update_password("staff", "temp")\n'
                )
            },
            False,
            "password",
        ),
        (
            {
                "e2e/test_indirect_param.py": (
                    "import pytest\n"
                    "from playwright.sync_api import Page\n\n"
                    "@pytest.fixture\n"
                    "def staff(request):\n"
                    "    yield request.param\n"
                    '    restore_password("staff")\n\n'
                    '@pytest.mark.parametrize("staff", ["alice"], indirect=True)\n'
                    "def test_pw(page: Page, staff) -> None:\n"
                    '    page.goto("https://staging.example.test")\n'
                    '    auth.update_password("staff", "temp")\n'
                )
            },
            True,
            "",
        ),
        (
            {
                "e2e/conftest.py": (
                    "import pytest\n\n"
                    "@pytest.fixture\n"
                    "def staff_pw():\n"
                    "    yield\n"
                    '    auth.update_password("staff", "orig")\n\n'
                    "@pytest.fixture(autouse=True)\n"
                    "def rogue_after():\n"
                    "    yield\n"
                    '    auth.update_password("staff", "temp")\n'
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
            {
                "e2e/conftest.py": (
                    "import pytest\n\n"
                    "@pytest.fixture\n"
                    "def staff_pw(request):\n"
                    '    request.addfinalizer(lambda: auth.update_password("staff", "orig"))\n'
                    "    return None\n"
                ),
                "e2e/test_pw.py": (
                    "from playwright.sync_api import Page\n\n"
                    "def test_pw(page: Page, staff_pw) -> None:\n"
                    '    page.goto("https://staging.example.test")\n'
                    '    auth.update_password("staff", "temp")\n'
                ),
            },
            True,
            "",
        ),
        (
            {
                "e2e/test_sync_async_td.py": (
                    "import unittest\n\n"
                    "class TestStaff(unittest.TestCase):\n"
                    "    async def asyncTearDown(self) -> None:\n"
                    '        await restore_password("staff")\n\n'
                    "    def test_pw(self) -> None:\n"
                    '        self.page.goto("https://staging.example.test")\n'
                    '        auth.update_password("staff", "temp")\n'
                )
            },
            False,
            "password",
        ),
        (
            {
                "e2e/conftest.py": (
                    "import pytest\n\n"
                    "@pytest.fixture\n"
                    "def staff_pw():\n"
                    "    yield\n"
                    '    auth.update_password("staff", "orig")\n\n'
                    "@pytest.fixture(autouse=True)\n"
                    "def rogue_reset():\n"
                    "    yield\n"
                    '    auth.reset_password("staff", "temporary")\n'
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
    ],
    ids=[
        "fail-py-update-user-by-id-quoted-password-key",
        "fail-py-update-quoted-password-key",
        "fail-py-update-user-by-id-quoted-role-key",
        "fail-py-update-quoted-role-key",
        "fail-cypress-options-post-session-revoke",
        "fail-cypress-options-post-session-revoke-reversed",
        "fail-playwright-regex-name-revoke-sessions",
        "fail-const-origin-in-playwright-project-block",
        "ok-py-with-context-manager-yield-restore",
        "fail-plain-pytest-class-leftover-unittest-teardown",
        "ok-py-parametrize-indirect-true-uses-fixture",
        "fail-conftest-unrelated-autouse-post-yield-beside-used-fixture",
        "ok-conftest-addfinalizer-lambda-update-password",
        "fail-sync-testcase-leftover-async-teardown",
        "fail-conftest-uncredited-autouse-reset-password",
    ],
)
def test_round8_account_cases(
    tmp_path: Path, files: dict[str, str], ok: bool, match: str
) -> None:
    _check_case(tmp_path, "acct", files, ok, match)
