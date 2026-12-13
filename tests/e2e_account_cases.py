"""Parametrized workflow and scope fixtures for hosted E2E account-restoration tests."""

from e2e_cleanup_cases import hosted_workflow

_PROJECTS_CONFIG = (
    "const port = Number(process.env.E2E_PORT ?? 3000);\n"
    "export default {\n"
    "  projects: [\n"
    '    { name: "local", testDir: "e2e/local", use: { baseURL: `http://127.0.0.1:${port}` } },\n'
    '    { name: "staging", testDir: "e2e/staging", use: { baseURL: "https://staging.example.test" } },\n'
    "  ],\n"
    "};\n"
)

WORKFLOW_SCOPE_CASES: list[tuple[dict[str, str], bool, str]] = [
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
                "        working-directory: .\n"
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
                "        working-directory: .\n"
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
                "        run: npx playwright test && python3 .hooks/hard-eng.py e2e-cleanup\n"
            )
        },
        False,
        "e2e-cleanup",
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
                "      - run: npx playwright test\n"
                "      - if: always()\n"
                "        run: python3 .hooks/hard-eng.py e2e-cleanup\n"
            )
        },
        False,
        "e2e-cleanup",
    ),
    (
        {
            ".github/workflows/e2e.yml": hosted_workflow(
                "      - if: always()\n"
                "        run: |\n"
                "          # Don't leave shared state behind\n"
                "          python3 .hooks/hard-eng.py e2e-cleanup\n"
            )
        },
        True,
        "",
    ),
    (
        {
            ".github/workflows/e2e.yml": hosted_workflow(
                "      - if: always()\n"
                "        run: uv run --no-project --with pyyaml python3 .hooks/hard-eng.py e2e-cleanup\n"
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
                "      HARD_ENG_E2E_RUN_ID: custom-${{ github.run_id }}\n"
                "    steps:\n"
                "      - run: npx playwright test\n"
                "  cleanup:\n"
                "    needs: staging-e2e\n"
                "    if: always()\n"
                "    runs-on: ubuntu-latest\n"
                "    steps:\n"
                "      - run: |\n"
                "          HARD_ENG_E2E_RUN_ID=custom-${{ github.run_id }}\n"
                "          python3 .hooks/hard-eng.py e2e-cleanup\n"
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
                "    steps:\n"
                "      - run: npx playwright install --with-deps chromium\n"
                "      - run: npm test\n"
                "        env:\n"
                "          E2E_BASE_URL: https://staging.example.test\n"
            )
        },
        False,
        "e2e-cleanup",
    ),
    (
        {
            "package.json": '{"name":"app","scripts":{"browser:run":"playwright test"}}\n',
            ".github/workflows/e2e.yml": (
                "name: Staging E2E\n"
                "on: [workflow_dispatch]\n"
                "jobs:\n"
                "  staging-e2e:\n"
                "    runs-on: ubuntu-latest\n"
                "    env:\n"
                "      E2E_BASE_URL: https://staging.example.test\n"
                "    steps:\n"
                "      - run: npm test\n"
                "      - if: always()\n"
                "        run: python3 .hooks/hard-eng.py e2e-cleanup\n"
                "      - run: npm run browser:run\n"
            ),
        },
        False,
        "e2e-cleanup",
    ),
    (
        {
            "package.json": '{"name":"app","scripts":{"browser:run":"playwright test"}}\n',
            ".github/workflows/e2e.yml": (
                "name: Staging E2E\n"
                "on: [workflow_dispatch]\n"
                "jobs:\n"
                "  staging-e2e:\n"
                "    runs-on: ubuntu-latest\n"
                "    env:\n"
                "      E2E_BASE_URL: https://staging.example.test\n"
                "    steps:\n"
                "      - run: npm run browser:run\n"
                "      - if: always()\n"
                "        run: python3 .hooks/hard-eng.py e2e-cleanup\n"
                "      - run: tar -czf report.tar.gz playwright-report\n"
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
                "jobs:\n"
                "  staging-e2e:\n"
                "    runs-on: ubuntu-latest\n"
                "    env:\n"
                "      E2E_BASE_URL: https://staging.example.test\n"
                "    steps:\n"
                "      - run: npx playwright test --config ./playwright.config.ts\n"
                "      - if: always()\n"
                "        run: python3 .hooks/hard-eng.py e2e-cleanup\n"
            ),
            "playwright.config.ts": "export default {};\n",
            "e2e/password.spec.ts": (
                'import { test } from "@playwright/test";\n'
                'test("hosted", async () => { await auth.updatePassword("a", "b"); });\n'
            ),
        },
        False,
        "password",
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
                "      - run: npx playwright test --config playwright.config.ts e2e/staging\n"
                "      - if: always()\n"
                "        run: python3 .hooks/hard-eng.py e2e-cleanup\n"
            ),
            "playwright.config.ts": 'export default { testDir: "e2e" };\n',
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
                "name: Local E2E\n"
                "on: [pull_request]\n"
                "env:\n"
                "  E2E_REPORT_URL: https://reports.example.test\n"
                "jobs:\n"
                "  local-e2e:\n"
                "    runs-on: ubuntu-latest\n"
                "    env:\n"
                "      E2E_BASE_URL: http://127.0.0.1:3000\n"
                "    steps:\n"
                "      - run: npx playwright test\n"
            )
        },
        True,
        "",
    ),
    (
        {
            "playwright.config.ts": (
                "export default {\n"
                "  use: {\n"
                "    baseURL:\n"
                "      process.env.BASE_URL ??\n"
                '      "https://staging.example.test",\n'
                "  },\n"
                "};\n"
            ),
            "e2e/password.spec.ts": (
                'import { test } from "@playwright/test";\n'
                'test("hosted", async () => { await auth.updatePassword("a", "b"); });\n'
            ),
        },
        False,
        "password",
    ),
    (
        {
            "e2e/password.spec.ts": (
                'import { test } from "@playwright/test";\n'
                'const BASE_URL = "https://staging.example.test";\n'
                'test("hosted", async ({ page }) => {\n'
                "  await page.goto(BASE_URL);\n"
                '  await auth.updatePassword("a", "b");\n'
                "});\n"
            )
        },
        False,
        "password",
    ),
    (
        {
            "playwright.config.ts": _PROJECTS_CONFIG,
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
            "playwright.config.ts": _PROJECTS_CONFIG,
            "e2e/staging/password.spec.ts": (
                'import { test } from "@playwright/test";\n'
                'test("staging", async () => { await auth.updatePassword("a", "b"); });\n'
            ),
        },
        False,
        "password",
    ),
    (
        {
            "apps/staff/playwright.config.ts": (
                'export default { use: { baseURL: "https://staging.example.test" } };\n'
            ),
            "apps/staff/backend/tests/test_password.py": (
                'def test_unit_password() -> None:\n    auth.update_password("staff", "tmp")\n'
            ),
        },
        True,
        "",
    ),
]

WORKFLOW_SCOPE_IDS: list[str] = [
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
    "fail-and-chained-cleanup-in-always-step",
    "fail-cleanup-inherits-subdir-working-directory",
    "ok-apostrophe-in-shell-comment-before-cleanup",
    "ok-uv-run-with-pyyaml-cleanup",
    "fail-unexported-run-id-in-downstream-cleanup",
    "fail-step-env-staging-after-playwright-install",
    "fail-cleanup-before-delegated-browser-run",
    "ok-cleanup-before-report-tar-archive",
    "fail-root-config-flag-does-not-hide-specs",
    "ok-positional-filter-narrows-config-testdir",
    "ok-workflow-report-url-stays-local",
    "fail-multiline-baseurl-staging-fallback",
    "fail-const-base-url-passed-to-goto",
    "ok-playwright-projects-keep-local-testdir-local",
    "fail-playwright-projects-still-checks-staging-testdir",
    "ok-js-config-default-dir-excludes-python-unit-tests",
]

ACCOUNT_R6_CASES: list[tuple[dict[str, str], bool, str]] = [
    (
        {
            "playwright.config.ts": (
                "export default {\n"
                '  testDir: "e2e",\n'
                '  use: { baseURL: "https://staging.example.test" },\n'
                "  projects: [\n"
                '    { name: "local", testDir: "e2e/local", use: { baseURL: `http://127.0.0.1:${process.env.E2E_PORT ?? 3000}` } },\n'
                '    { name: "staging", testDir: "e2e/staging" },\n'
                "  ],\n"
                "};\n"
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
            "playwright.config.ts": (
                "export default {\n"
                "  metadata: { url: process.env.PREVIEW_URL },\n"
                "  use: { baseURL: `http://127.0.0.1:${process.env.E2E_PORT ?? 3000}` },\n"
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
            "apps/preview/playwright.config.ts": (
                "export default {\n"
                "  use: { baseURL: `http://127.0.0.1:${process.env.E2E_PORT ?? 3000}` },\n"
                "};\n"
            ),
            "apps/preview/e2e/password.spec.ts": (
                'import { test } from "@playwright/test";\n'
                'test("local", async () => { await auth.updatePassword("a", "b"); });\n'
            ),
        },
        True,
        "",
    ),
    (
        {
            "e2e/password.spec.ts": (
                'import { test } from "@playwright/test";\n'
                'test("uncalled ref", async ({ page }) => {\n'
                '  await page.goto("https://staging.example.test");\n'
                "  try {\n"
                '    await auth.updatePassword("staff", "temp");\n'
                "  } finally {\n"
                "    await Promise.all([page.close(), restorePassword]);\n"
                "  }\n"
                "});\n"
            )
        },
        False,
        "password",
    ),
    (
        {
            "e2e/password.spec.ts": (
                'import { staffTest, adminTest } from "./fixtures";\n'
                'staffTest.describe("accounts", () => {\n'
                "  staffTest.afterEach(async () => { await auth.restorePassword(); });\n"
                '  adminTest("changes password", async ({ page }) => {\n'
                '    await page.goto("https://staging.example.test");\n'
                '    await auth.updatePassword("staff", "temp");\n'
                "  });\n"
                "});\n"
            )
        },
        False,
        "password",
    ),
    (
        {
            "e2e/sessions.spec.ts": (
                'import { test, type Locator } from "@playwright/test";\n'
                'test("typed locator", async ({ page }) => {\n'
                '  await page.goto("https://staging.example.test");\n'
                '  const revokeButton: Locator = page.getByRole("button", { name: "Revoke sessions" });\n'
                "  await revokeButton.click();\n"
                "});\n"
            )
        },
        False,
        "session",
    ),
    (
        {
            "e2e/sessions.spec.ts": (
                'import { test, expect } from "@playwright/test";\n'
                'test("checks label", async ({ page }) => {\n'
                '  await page.goto("https://staging.example.test");\n'
                '  const button = page.getByRole("button", { name: "Revoke sessions" });\n'
                "  await expect(button).toBeVisible();\n"
                "});\n"
                'test("fixture button", async ({ button }) => {\n'
                "  await button.click();\n"
                "});\n"
            )
        },
        True,
        "",
    ),
    (
        {
            "e2e/password.spec.ts": (
                'import { test, expect } from "@playwright/test";\n'
                'test("cancels password form", async ({ page }) => {\n'
                '  await page.goto("https://staging.example.test");\n'
                '  await page.getByLabel("New password").fill("weak");\n'
                '  await expect(page.getByText("Too short")).toBeVisible();\n'
                '  await page.getByRole("button", { name: "Cancel" }).click();\n'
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
                'test("shorthand", async ({ page }) => {\n'
                '  await page.goto("https://staging.example.test");\n'
                '  const password = "temp";\n'
                "  await supabase.auth.admin.updateUserById(id, { password });\n"
                "});\n"
            )
        },
        False,
        "password",
    ),
    (
        {
            "e2e/role.spec.ts": (
                'import { test } from "@playwright/test";\n'
                'test("selects role", async ({ page }) => {\n'
                '  await page.goto("https://staging.example.test");\n'
                '  await page.getByLabel("Role").selectOption("admin");\n'
                '  await page.getByRole("button", { name: "Save" }).click();\n'
                "});\n"
            )
        },
        False,
        "role",
    ),
    (
        {
            ".github/workflows/e2e.yml": (
                "name: e2e\non: push\njobs:\n  e2e:\n    runs-on: ubuntu-latest\n"
                "    env:\n"
                "      E2E_BASE_URL: https://staging.example.test\n"
                "    steps:\n"
                "      - run: pytest e2e/\n"
                "      - if: always()\n"
                "        run: python3 .hooks/hard-eng.py e2e-cleanup\n"
            ),
            "conftest.py": (
                "import pytest\n\n"
                "@pytest.fixture(autouse=True)\n"
                "def staff_guard(request):\n"
                '    auth.update_password("staff", "temp")\n'
                "    assert True\n"
                "    request.addfinalizer(restore_password)\n"
            ),
            "e2e/test_smoke.py": (
                "from playwright.sync_api import Page\n\n"
                "def test_ok(page: Page) -> None:\n"
                "    assert page is not None\n"
            ),
        },
        False,
        "password",
    ),
    (
        {
            "e2e/conftest.py": (
                "import pytest\n\n"
                "@pytest.fixture(autouse=True)\n"
                "def bad_guard():\n"
                "    yield\n"
                '    auth.update_password("staff", "temporary")\n'
            ),
            "e2e/test_smoke.py": (
                "from playwright.sync_api import Page\n\n"
                "def test_ok(page: Page) -> None:\n"
                '    page.goto("https://staging.example.test")\n'
            ),
            ".github/workflows/e2e.yml": (
                "name: e2e\non: push\njobs:\n  e2e:\n    runs-on: ubuntu-latest\n"
                "    env:\n"
                "      E2E_BASE_URL: https://staging.example.test\n"
                "    steps:\n"
                "      - run: pytest e2e/\n"
                "      - if: always()\n"
                "        run: python3 .hooks/hard-eng.py e2e-cleanup\n"
            ),
        },
        False,
        "password",
    ),
    (
        {
            "e2e/test_staff.py": (
                "from playwright.sync_api import Page\n\n"
                "def teardown_function() -> None:\n"
                "    restore_password()\n\n"
                "class TestStaff:\n"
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
            "e2e/test_staff.py": (
                "import pytest\n"
                "from playwright.sync_api import Page\n\n"
                '@pytest.fixture(name="staff_guard")\n'
                "def _guard():\n"
                "    yield\n"
                "    restore_password()\n\n"
                "def test_pw(page: Page, staff_guard) -> None:\n"
                '    page.goto("https://staging.example.test")\n'
                '    auth.update_password("staff", "temp")\n'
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
                'pytestmark = pytest.mark.usefixtures("staff_guard")\n\n'
                "@pytest.fixture\n"
                "def staff_guard():\n"
                "    yield\n"
                "    restore_password()\n\n"
                "def test_pw(page: Page) -> None:\n"
                '    page.goto("https://staging.example.test")\n'
                '    auth.update_password("staff", "temp")\n'
            )
        },
        True,
        "",
    ),
    (
        {
            "e2e/test_staff.py": (
                "from playwright.sync_api import Page\n\n"
                "def test_pw(page: Page, request) -> None:\n"
                '    page.goto("https://staging.example.test")\n'
                "    try:\n"
                "        request.addfinalizer(restore_password)\n"
                '        auth.update_password("staff", "temp")\n'
                "    finally:\n"
                "        page.close()\n"
            )
        },
        True,
        "",
    ),
]

ACCOUNT_R6_IDS: list[str] = [
    "ok-root-testdir-with-local-project-override",
    "ok-metadata-preview-url-with-loopback-baseurl",
    "ok-apps-preview-dir-with-loopback-baseurl",
    "fail-uncalled-restore-reference-in-promise-all",
    "fail-mismatched-extended-fixture-aftereach",
    "fail-ts-typed-locator-revoke-click",
    "ok-sibling-test-fixture-param-not-tainted",
    "ok-password-validation-then-click-cancel",
    "fail-shorthand-password-object-update",
    "fail-role-select-option-and-save",
    "fail-root-conftest-late-finalizer-scoped-e2e",
    "fail-conftest-unmotivated-post-yield-write",
    "fail-module-teardown-function-for-class-test",
    "ok-pytest-fixture-custom-name",
    "ok-pytestmark-module-usefixtures",
    "ok-addfinalizer-inside-try-before-write",
]
