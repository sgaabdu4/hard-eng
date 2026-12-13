# Local E2E servers

Use this when E2E configs or scripts start or target a local app server.

- A reused server or app must run this checkout's current build.
- Read the local server port or base URL from an environment variable (such as `E2E_PORT` or `PLAYWRIGHT_BASE_URL`) or a free-port helper (`getPort`, `port: 0`, or binding port `0`), so parallel worktrees do not collide.
- Never hard-code a fixed `localhost` port in `playwright.config.*`, `cypress.config.*`, E2E scripts or `package.json` E2E scripts; reading `process.env.CI` alone does not count as a port variable.
- Example in `playwright.config.ts`:

```ts
const port = Number(process.env.E2E_PORT ?? 3000);
const baseURL = process.env.PLAYWRIGHT_BASE_URL ?? `http://127.0.0.1:${port}`;
export default defineConfig({
  use: { baseURL },
  webServer: { command: `PORT=${port} npm run dev`, url: baseURL },
});
```

- In shell E2E scripts, read `${E2E_PORT:-3000}` or allocate a free port by binding port `0`, and pass `"$PORT"` to both the server and the test runner.
- In teardown, stop only the PID or process group that this run started (such as `SERVER_PID=$!; trap 'kill "$SERVER_PID"' EXIT`, `child.kill()`, or `process.kill(pid)`). Never kill servers by port or process name (`pkill`, `killall`, `fuser -k`, `lsof ... | xargs kill`, `kill-port`, `taskkill /IM`).
