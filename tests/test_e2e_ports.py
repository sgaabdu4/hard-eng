"""Regression tests for E2E port and teardown scanner precision from review round 1."""

import json
from pathlib import Path

import pytest
from e2e_cleanup_cases import repo_with_files
from whole_project import validate_whole_project


@pytest.mark.parametrize(
    ("files", "should_pass"),
    [
        (
            {
                "playwright.config.ts": (
                    "const API = process.env.API_URL;\n"
                    "const APP_PORT = 4173;\n"
                    "export default {\n"
                    "  use: { baseURL: `http://127.0.0.1:${APP_PORT}` },\n"
                    "  webServer: { command: `PORT=${APP_PORT} npm run dev`, port: APP_PORT },\n"
                    "};\n"
                )
            },
            False,
        ),
        (
            {
                "playwright.config.ts": (
                    "const PORTAL_TIMEOUT = 3000;\n"
                    'export default { timeout: PORTAL_TIMEOUT, testDir: "e2e" };\n'
                )
            },
            True,
        ),
        (
            {
                "playwright.config.ts": (
                    'server.listen({ port: 0 }); export default { webServer: { command: "npm run dev", port: 4173 } };\n'
                )
            },
            False,
        ),
        (
            {
                "package.json": json.dumps(
                    {
                        "name": "app",
                        "scripts": {
                            "test:e2e": 'wait-on "${E2E_BASE_URL:-http://localhost:3000}" && curl http://localhost:4000/seed && playwright test'
                        },
                    }
                )
            },
            False,
        ),
        (
            {
                "scripts/e2e.mjs": (
                    'import http from "node:http";\n'
                    'http.createServer().listen(3000, "127.0.0.1");\n'
                )
            },
            False,
        ),
        (
            {
                "scripts/e2e_server.py": (
                    'import socket\ns = socket.socket()\ns.bind(("127.0.0.1", 3000))\n'
                )
            },
            False,
        ),
        (
            {
                "playwright.config.ts": (
                    "export default {\n"
                    "  webServer: { command: 'vite --port \"3000\"' },\n"
                    "};\n"
                )
            },
            False,
        ),
        (
            {
                "playwright.config.ts": (
                    "export default {\n"
                    '  webServer: { command: "npm run dev", "port": 4173 },\n'
                    "};\n"
                )
            },
            False,
        ),
        (
            {
                "playwright.config.ts": (
                    'export default { globalSetup: "./tests/global-setup.ts" };\n'
                ),
                "tests/global-setup.ts": (
                    'import http from "node:http";\n'
                    'export default function setup() { http.createServer().listen(4173, "127.0.0.1"); }\n'
                ),
            },
            False,
        ),
        (
            {
                "package.json": json.dumps(
                    {
                        "name": "app",
                        "scripts": {"test:e2e": "bash scripts/run-browser-tests.sh"},
                    }
                ),
                "scripts/run-browser-tests.sh": (
                    "#!/bin/sh\nvite --port 3000 &\nplaywright test\n"
                ),
            },
            False,
        ),
        (
            {
                "playwright.config.ts": (
                    'export default { globalTeardown: "./tests/global-teardown.ts" };\n'
                ),
                "tests/global-teardown.ts": (
                    'import { execSync } from "node:child_process";\n'
                    'export default function teardown() { execSync("pkill -f next"); }\n'
                ),
            },
            False,
        ),
        (
            {"scripts/e2e.sh": ('#!/bin/sh\npid=$(lsof -ti :"$PORT")\nkill "$pid"\n')},
            False,
        ),
        (
            {
                "scripts/e2e.sh": (
                    '#!/bin/sh\nPORT="${E2E_PORT:-3000}"\n'
                    'lsof -i :"$PORT" >/dev/null 2>&1; kill "$SERVER_PID"\n'
                )
            },
            True,
        ),
        (
            {"scripts/e2e.sh": ("#!/bin/sh\nssh -p 2222 ci@server true\n")},
            True,
        ),
        (
            {"cypress.json": '{"baseUrl": "http://localhost:3000"}\n'},
            True,
        ),
        (
            {
                "scripts/e2e.ts": (
                    "await waitForApi(process.env.API_URL)\n"
                    "await fetch('http://localhost:4173/health')\n"
                )
            },
            False,
        ),
        (
            {
                "scripts/e2e.mjs": (
                    'import http from "node:http";\n'
                    "http.createServer().listen(\n"
                    "  3000,\n"
                    '  "127.0.0.1"\n'
                    ");\n"
                )
            },
            False,
        ),
        (
            {
                "package.json": json.dumps(
                    {
                        "name": "app",
                        "scripts": {
                            "test:e2e": "npm run browser:run",
                            "browser:run": "bash scripts/run-browser-tests.sh",
                        },
                    }
                ),
                "scripts/run-browser-tests.sh": (
                    "#!/bin/sh\nvite --port 3000 &\nplaywright test\n"
                ),
            },
            False,
        ),
        (
            {
                "scripts/e2e.sh": (
                    '#!/bin/sh\npid=$(\n  lsof -ti :"$PORT"\n)\nkill "$pid"\n'
                )
            },
            False,
        ),
        (
            {
                "playwright.config.ts": (
                    "const port = 4173;\n"
                    'export default { webServer: { command: "npm run preview", port } };\n'
                )
            },
            False,
        ),
        (
            {
                "package.json": json.dumps(
                    {
                        "name": "app",
                        "scripts": {
                            "test:e2e": "npm run dev -- -p 4173",
                            "dev": "vite",
                        },
                    }
                )
            },
            False,
        ),
        (
            {
                "package.json": json.dumps(
                    {
                        "name": "app",
                        "scripts": {"test:e2e": "playwright test e2e/help.spec.ts"},
                    }
                ),
                "e2e/help.spec.ts": (
                    'import { expect, test } from "@playwright/test";\n'
                    'test("shows local url", async ({ page }) => {\n'
                    '  await expect(page.getByText("http://localhost:3000")).toBeVisible();\n'
                    "});\n"
                ),
            },
            True,
        ),
        (
            {
                "package.json": json.dumps(
                    {
                        "name": "app",
                        "scripts": {"test:e2e": "bash run-browser-tests.sh"},
                    }
                ),
                "run-browser-tests.sh": "#!/bin/sh\nvite --port 3000 &\nplaywright test\n",
            },
            False,
        ),
        (
            {"scripts/e2e.sh": ('#!/bin/sh\nlsof -ti :"$PORT" |\n  xargs kill -9\n')},
            False,
        ),
        (
            {
                "scripts/e2e.sh": (
                    '#!/bin/sh\ncleanup() { kill "$pid"; }\n'
                    "trap cleanup EXIT\n"
                    'pid=$(lsof -ti :"$PORT")\n'
                )
            },
            False,
        ),
        (
            {
                "playwright.config.ts": (
                    "const port = process.env.CI ? 4173 : 3000;\n"
                    "export default { webServer: { command: `PORT=${port} npm run dev`, port } };\n"
                )
            },
            False,
        ),
        (
            {
                "playwright.config.ts": (
                    "export default {\n"
                    '  webServer: { command: "npm run dev", port: process.env.SERVER_MODE === "preview" ? 4173 : 3000 },\n'
                    "};\n"
                )
            },
            False,
        ),
        (
            {
                "playwright.config.ts": (
                    'export default { webServer: { command: "npm run preview", url: process.env.E2E_BASE_URL } };\n'
                ),
                "package.json": json.dumps(
                    {
                        "name": "app",
                        "scripts": {"preview": "vite preview --port 4173"},
                    }
                ),
            },
            False,
        ),
        (
            {
                "scripts/e2e.sh": (
                    "#!/bin/sh\nnext dev \\\n  -p 3000 &\nplaywright test\n"
                )
            },
            False,
        ),
        (
            {
                "package.json": json.dumps(
                    {
                        "name": "app",
                        "scripts": {
                            "test:e2e": "pnpm run dev -p 4173",
                            "dev": "next dev",
                        },
                    }
                )
            },
            False,
        ),
        (
            {
                "scripts/e2e.sh": (
                    '#!/bin/sh\ncleanup() { kill "$pid"; }\n'
                    "trap cleanup EXIT\n"
                    'PORT="${E2E_PORT:-3000}"\n'
                    'vite --port "$PORT" &\n'
                    "pid=$!\n"
                    'diag() { local pid=$(lsof -ti :"$PORT"); echo "$pid"; }\n'
                )
            },
            True,
        ),
        (
            {
                "playwright.config.ts": (
                    "const port = Number(process.env.E2E_PORT ?? 3000);\n"
                    "export default {\n"
                    "  use: { baseURL: `http://127.0.0.1:${port}` },\n"
                    "  metadata: { port: 4173 },\n"
                    "};\n"
                )
            },
            True,
        ),
        (
            {
                "playwright.config.ts": (
                    "export default {\n"
                    '  webServer: { command: "npm run dev", env: { PORT: "4173" } },\n'
                    "};\n"
                )
            },
            False,
        ),
        (
            {
                "scripts/e2e-start.ts": (
                    'import { spawn } from "node:child_process";\n'
                    'spawn("vite", ["--port", "4173"]);\n'
                )
            },
            False,
        ),
        (
            {
                "playwright.config.ts": (
                    "export default {\n"
                    '  webServer: { cwd: "apps/staff", command: "npm run dev" },\n'
                    "};\n"
                ),
                "apps/staff/package.json": '{"scripts": {"dev": "next dev -p 4173"}}\n',
            },
            False,
        ),
        (
            {
                "playwright.config.ts": (
                    "export default {\n"
                    '  webServer: { command: "npm run dev -- -p 4173" },\n'
                    "};\n"
                ),
                "package.json": '{"scripts": {"dev": "next dev"}}\n',
            },
            False,
        ),
        (
            {
                "playwright.config.ts": (
                    "export default {\n"
                    '  use: { baseURL: process.env.SERVER_MODE === "preview" ? "http://localhost:4173" : "http://localhost:3000" },\n'
                    "};\n"
                )
            },
            False,
        ),
        (
            {
                "playwright.config.ts": (
                    "const port =\n"
                    "  process.env.CI\n"
                    "    ? 4173\n"
                    "    : 3000;\n"
                    "export default {\n"
                    "  webServer: { command: `PORT=${port} next start`, port },\n"
                    "};\n"
                )
            },
            False,
        ),
        (
            {
                "scripts/e2e-teardown.sh": (
                    "#!/usr/bin/env bash\n"
                    "cleanup() {\n"
                    '  local pid=$(lsof -ti :"${PORT}")\n'
                    '  kill "$pid"\n'
                    "}\n"
                )
            },
            False,
        ),
        (
            {
                "scripts/e2e-teardown.sh": (
                    '#!/usr/bin/env bash\nkill "$(\n  lsof -ti :3000\n)"\n'
                )
            },
            False,
        ),
        (
            {
                "playwright.config.ts": (
                    "export default {\n"
                    '  testDir: "browser-tests",\n'
                    "  use: { baseURL: `http://127.0.0.1:${process.env.E2E_PORT ?? 3000}` },\n"
                    "};\n"
                ),
                "browser-tests/smoke.spec.ts": (
                    'import { test } from "@playwright/test";\n'
                    'import { execSync } from "node:child_process";\n'
                    'test.afterAll(() => { execSync("pkill -f next"); });\n'
                ),
            },
            False,
        ),
        (
            {
                "scripts/e2e-teardown.sh": (
                    "#!/usr/bin/env bash\n"
                    'echo "Never use pkill; stopping own server"\n'
                    'kill "$SERVER_PID"\n'
                )
            },
            True,
        ),
        (
            {
                "playwright.config.ts": (
                    "const port: number = 4173;\n"
                    "export default {\n"
                    "  webServer: { command: `PORT=${port} next start`, port },\n"
                    "};\n"
                )
            },
            False,
        ),
        (
            {"scripts/e2e_server.py": ('app.run(host="127.0.0.1", port=5000)\n')},
            False,
        ),
        (
            {
                "playwright.config.ts": (
                    "export default {\n"
                    '  use: { baseURL: process.env.APP_URL ? "http://localhost:3000" : "https://qa.example.test" },\n'
                    "};\n"
                )
            },
            False,
        ),
        (
            {
                "scripts/e2e-teardown.sh": (
                    '#!/usr/bin/env bash\nfuser -kn tcp "$PORT"\n'
                )
            },
            False,
        ),
        (
            {
                "scripts/e2e-teardown.ts": (
                    'console.warn("Avoid pkill in teardown");\nchild.kill();\n'
                )
            },
            True,
        ),
        (
            {
                "playwright.config.ts": (
                    "export default {\n"
                    '  webServer: { cwd: "apps/staff", command: "npm run dev" },\n'
                    "};\n"
                ),
                "package.json": '{"scripts": {"dev": "next dev -p 4173"}}\n',
                "apps/staff/package.json": '{"scripts": {"dev": "next dev -p ${E2E_PORT:-3000}"}}\n',
            },
            True,
        ),
        (
            {
                "package.json": '{"scripts": {"browser:run": "vite --port 4173 & playwright test"}}\n',
            },
            False,
        ),
        (
            {
                "playwright.config.ts": (
                    "export default {\n"
                    '  webServer: { command: "bash scripts/start-preview.sh" },\n'
                    "  use: { baseURL: `http://127.0.0.1:${process.env.E2E_PORT ?? 3000}` },\n"
                    "};\n"
                ),
                "scripts/start-preview.sh": "#!/usr/bin/env bash\nvite preview --port 4173\n",
            },
            False,
        ),
        (
            {
                "playwright.config.ts": (
                    "export default {\n"
                    '  testDir: ".",\n'
                    '  testMatch: "**/*.e2e.ts",\n'
                    "  use: { baseURL: `http://127.0.0.1:${process.env.E2E_PORT ?? 3000}` },\n"
                    "};\n"
                ),
                "scripts/deploy.sh": "#!/usr/bin/env bash\npkill -f old-worker\n",
            },
            True,
        ),
    ],
    ids=[
        "fail-unrelated-api-url-hides-fixed-const",
        "ok-portal-timeout-const",
        "fail-same-line-port-zero-beside-fixed-port",
        "fail-second-localhost-url-in-package-script",
        "fail-js-listen-fixed-port",
        "fail-py-bind-fixed-port",
        "fail-quoted-port-flag",
        "fail-quoted-port-key",
        "fail-global-setup-target-file",
        "fail-package-script-target-file",
        "fail-global-teardown-target-file",
        "fail-multiline-lsof-pid-kill",
        "ok-lsof-probe-semicolon-own-pid-kill",
        "ok-ssh-dash-p-non-server",
        "ok-legacy-cypress-json-out-of-scope",
        "fail-asi-prev-line-api-url-does-not-guard-fetch",
        "fail-multiline-listen-fixed-port",
        "fail-delegated-npm-run-script-target",
        "fail-multiline-subshell-lsof-pid-kill",
        "fail-shorthand-const-port-property",
        "fail-forwarded-npm-run-dash-p-flag",
        "ok-package-script-spec-arg-not-port-checked",
        "fail-root-level-shell-script-target",
        "fail-multiline-pipe-lsof-kill",
        "fail-trap-cleanup-defined-before-lsof-assign",
        "fail-const-ternary-ci-fixed-ports",
        "fail-direct-ternary-server-mode-fixed-ports",
        "fail-webserver-npm-run-preview-fixed-port",
        "fail-backslash-continued-next-dev-dash-p",
        "fail-pnpm-run-without-double-dash-forwards-port",
        "ok-local-lsof-in-diag-does-not-taint-global-pid",
        "ok-metadata-port-alongside-env-baseurl",
        "fail-webserver-env-fixed-port",
        "fail-spawn-array-port-flag",
        "fail-webserver-cwd-package-script",
        "fail-webserver-command-forwarded-port-flag",
        "fail-ternary-fixed-localhost-base-urls",
        "fail-multiline-ternary-const-port",
        "fail-local-pid-lsof-brace-expansion-kill",
        "fail-multiline-subshell-lsof-kill",
        "fail-configured-testdir-pkill-in-afterall",
        "ok-diagnostic-echo-mentioning-pkill",
        "fail-ts-typed-const-port",
        "fail-python-flask-app-run-port",
        "fail-ternary-env-condition-with-fixed-local-branch",
        "fail-fuser-combined-kn-flag",
        "ok-js-console-warn-mentioning-pkill",
        "ok-webserver-cwd-does-not-scan-unrelated-root-dev",
        "fail-non-e2e-named-pkg-script-running-playwright",
        "fail-webserver-bash-script-fixed-port",
        "ok-root-testdir-dot-does-not-scan-deploy-script",
    ],
)
def test_e2e_ports_round1_review_cases(
    tmp_path: Path, files: dict[str, str], should_pass: bool
) -> None:
    root = repo_with_files(tmp_path / "ports-r1", files)
    if should_pass:
        validate_whole_project(root)
    else:
        with pytest.raises(ValueError, match="E2E-PORTS"):
            validate_whole_project(root)
