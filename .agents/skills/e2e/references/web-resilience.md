# Web resilience, browser floor and throttled profiling

Apply to web apps and PWAs alongside [E2E](../SKILL.md) and [Modern Web Guidance](https://developer.chrome.com/docs/modern-web-guidance) (native platform APIs, progressive enhancement, performance and accessibility).

## Version skew + forward-compatible parsing

- **Additive server payloads**: client parsers reading server responses or synced rows ignore unknown fields and handle unknown enum values cleanly (safe fallback value or explicit version-upgrade prompt) instead of throwing on open tabs after a backend deploy. Keep strict enum validation for user and API *request* inputs.
- **Test skew**: add unit or contract tests proving client parsers survive an added field and an unknown enum value during sign-in and sync.

## Service worker lifecycle

- **Safe tab updates**: never combine `skipWaiting()` / `clients.claim()` with immediate eviction of active build caches unless open tabs recover cleanly (keep prior build assets until tabs reload, or reload safely on stale dynamic-import chunk failures such as 404 or SPA HTML fallback responses).
- **`controllerchange` reload**: listen for `navigator.serviceWorker` `controllerchange` with a single-reload guard so an activating worker refreshes open tabs once without a reload loop.
- **Check on foreground resume**: call `registration.update()` when the tab returns to foreground (`visibilitychange` to `visible`), not only at initial load.
- **Caching hygiene**: use `NetworkFirst` for HTML navigations and `CacheFirst` with quota/expiry limits for hashed immutable assets; avoid `Cache-Control: no-store` on non-sensitive pages so Back-Forward Cache (bfcache) stays usable.

## Error classification

- **No blanket offline catch**: never catch errors around auth, sync or lazy chunk imports and label HTTP 4xx/5xx responses, active-session conflicts (such as `401 session_already_exists`), parse failures or missing lazy chunks as "offline" / "no signal", or swallow them without error reporting.
- **Separate recovery paths**: show an offline state only for genuine network errors (for example `fetch` `TypeError` when offline); handle session conflicts, stale build chunks and unexpected errors with distinct recovery messages and error reporting.

## Browser support floor + WebKit

- **Declared floor**: default to **Baseline Widely available** (interoperable across Chrome, Edge, Firefox and Safari for at least 30 months—safe without fallbacks). When a project targets older Safari/WebKit, older Chrome or a restricted runtime, declare that floor explicitly (`browserslist`, `Baseline YYYY`, or browser versions in `AGENTS.md` or `package.json`).
- **Feature detection + fallback**: any API or CSS feature outside the declared floor (Newly available or Limited availability—for example Popover API, `content-visibility`, Invoker commands `commandfor`, View Transitions, `scheduler.yield()`, `@supports at-rule()`, Web Install API) requires feature detection (`@supports`, `CSS.supports()`, `'prop' in obj`, `typeof ... === 'function'`) and a graceful fallback.
- **Safari / WebKit verification**: where a web project targets Safari or iOS, run critical journeys in WebKit (such as a Playwright `webkit` project) alongside Chromium to catch Safari-only CSS, JS and Web API failures.

## Throttled mobile profiling + budgets

- **Throttled journeys**: localhost unthrottled Chromium hides mobile bottlenecks. Profile **boot**, **sign-in** and **first interactive list** journeys under throttled network + mobile CPU (Playwright/CDP `Network.emulateNetworkConditions` and `Emulation.setCPUThrottlingRate`, such as 4× CPU slowdown):
  - **Default**: **Slow 4G** + mobile CPU throttling with explicit budgets for LCP (e.g. `<= 2500 ms` or project target), INP (`<= 200 ms`; break tasks over 50 ms with `scheduler.yield()` + `setTimeout` fallback), CLS (`<= 0.1`), transfer bytes and dynamic-chunk/API request waterfalls, plus slow-network auth/sync resilience.
  - **Constrained networks**: when users rely on poor mobile links, also profile from **2G upwards** (Slow 2G / 2G / Slow 3G / Fast 3G / 4G + mobile CPU) to expose chunk waterfalls and premature timeouts.

These rules stay in review and E2E verification rather than static source checks because static scans cannot distinguish strict request validation from additive response parsers, framework-managed service-worker reloaders or localized error copy without false positives.
