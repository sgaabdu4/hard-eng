# Device budget baselines

Type: research
Status: answered
Assignee: research builder
Blocked by: none

## Question

What do cold start, slow-frame share and peak memory measure on one fixed low-end Android device and one iPhone, in profile mode, for the Flutter scaffold, over 5 runs each? And what spread do throttled lab runs of LCP, INP and CLS show for the web scaffolds? The spread decides whether a blocking ceiling is stable. Until then these stay out of the checks; web bytes and app size go ahead in slice 12.

The answer gives each metric (cold start, slow-frame share, peak memory, web INP as the main-thread case, LCP, CLS) a dated disposition: the spread that justifies a budget (for example a run-to-run spread under 10%), the journey that drives it, and what happens when the spread is too high (the metric stays a report). Each adopted ceiling gets an acceptance test that fails when a run passes it.

## Answer (15 Dec 2026)

### Web half: measured on 15 Dec 2026

**How the scaffolds were made.**
- I cloned develop at 65daf87 with its submodules. In an empty git repository for each stack, I ran the same step the CI `new project` job runs: `sh <source>/setup.sh <source> --new <stack>`.
- The resolved versions, because the scaffold step floats them to the latest:
  - Vite: Vite 8.4.2 with React 19.3.1.
  - Next.js: Next.js 16.5.1 with React 19.3.1.
  - OpenNext: Next.js 16.5.1, `@opennextjs/cloudflare` 1.21.0 and Wrangler 4.173.1.
- How each build was served, one server at a time, each stopped afterwards:
  - Vite: `vite build`, served by `vite preview`;
  - Next.js: `next build`, served by `next start`;
  - OpenNext: `opennextjs-cloudflare build`, served by its local `opennextjs-cloudflare preview` (Wrangler local mode; the images binding ran locally; no deploy and no login).

**How the runs were made.**
- Lighthouse 13.8.0 (latest stable, released 9 Dec 2026), with headless Chrome 158.0.8127.108 and the default mobile preset. There were 5 runs per scaffold.
- That preset uses the `simulate` throttling method: 150 ms RTT, 1,638.4 Kbps and a 4x CPU slowdown. The method "records an unthrottled page load, then models network latency, throughput, and CPU slowdown mathematically using Lantern". So LCP and TBT are modelled values, not observed ones.
- INP: 5 scripted runs per scaffold with web-vitals 6.2.3, loaded from a local file. They used puppeteer-core 26.1.0, a real CDP 4x CPU slowdown (`Emulation.setCPUThrottlingRate`) and a mobile viewport. Each run made 5 trusted taps (`page.tap`) on the journey target.
- Spread is (max - min) / median.
- The runs went one after another on a shared Mac. Lighthouse's `benchmarkIndex` moved between 2,736 and 3,252 across the 15 runs, so the host itself varied by about 17%.

| Scaffold | Metric | 5 runs | Median | Range | Spread |
|---|---|---|---|---|---|
| Vite | LCP | 1394, 1354, 1353, 1353, 1353 ms | 1353 ms | 41 ms | 3.0% |
| Vite | CLS | 0, 0, 0, 0, 0 | 0 | 0 | undefined (median 0) |
| Vite | TBT | 0, 0, 0, 0, 0 ms | 0 ms | 0 | undefined (median 0) |
| Vite | INP (tap the counter button) | 32 ms each | 32 ms | 0 | 0% |
| Next.js | LCP | 831, 757, 762, 758, 756 ms | 758 ms | 74 ms | 9.8% |
| Next.js | CLS | 0, 0, 0, 0, 0 | 0 | 0 | undefined (median 0) |
| Next.js | TBT | 62, 31, 38, 30, 29 ms | 31 ms | 32 ms | 103% |
| Next.js | INP (tap the heading; no control on the screen) | 32 ms each | 32 ms | 0 | 0% |
| OpenNext | LCP | 784, 804, 766, 784, 770 ms | 784 ms | 38 ms | 4.8% |
| OpenNext | CLS | 0, 0, 0, 0, 0 | 0 | 0 | undefined (median 0) |
| OpenNext | TBT | 12, 11, 12, 12, 12 ms | 12 ms | 1.5 ms | 12.5% |
| OpenNext | INP (tap the main area; no control on the screen) | 32 ms each | 32 ms | 0 | 0% |

**Dispositions (15 Dec 2026).** A scaffold number is not a ceiling for a real app. A ceiling at a project's measured median, as slice 12 sets for bytes, would fail unchanged builds inside the measured spread, so no metric below gets a median ceiling yet.

- **LCP: blocks on the web.dev "good" limit of 2.5 s, as CLS blocks on 0.1.** The journey is a cold load of the start route with the Lighthouse mobile preset.
  - The spread is under 10% on all three scaffolds: 3.0%, 9.8% and 4.8%.
  - A median ceiling would not be stable. Next.js gave 762 ms and 831 ms against its 758 ms median, so 2 of its 5 unchanged runs would fail it. Its spread comes from the first run alone.
  - The absolute limit is far above every measured run (the highest is 1,394 ms), so unchanged builds stay under it.
  - A tighter relative ceiling needs repeated runs of an unchanged build on the CI runner. This Mac is not the runner.
- **CLS: eligible to block on an absolute limit, not a relative one.**
  - All 15 runs gave 0, so the spread has no value.
  - A ceiling from the median would be 0, and any shift at all would fail it. Use the web.dev "good" limit of 0.1 instead, for the cold load of the start route.
- **TBT: stays a report.** Spreads were 103% and 12.5%; on Vite every run was 0, so the spread has no value. It is a modelled load metric, and web.dev calls it "a reasonable proxy metric for INP, but it's not a substitute".
- **INP (the main-thread case): blocks on the web.dev "good" limit of 200 ms, on each project journey that taps a control with a handler.** A start screen with no control owes no INP journey. A relative ceiling stays out, for the reasons below.
  - Every run on every scaffold gave 32 ms. The same 32 ms came from a tap on static text with no handler.
  - So the value is the frame floor under a 4x slowdown, not the cost of the journey.
  - Event Timing durations are "rounded to the nearest 8ms". One step is 25% of a 32 ms median, so the 0% spread is not proof of a stable number.
  - The two Next.js scaffolds have no control on their start screen. Only Vite has a journey: one counter button.
  - A relative INP ceiling needs a project's own main journey with real work behind it, a spread under 10% and a median well above the 8 ms step. The absolute 200 ms limit needs none of these: it is more than 6 times the 32 ms floor.

### Flutter half: blocked

- Cold start, slow-frame share and peak memory need profile mode. The Flutter build-modes page says: "Profile mode is disabled on the emulator and simulator, because their behavior is not representative of real performance", and "Measure performance in profile mode on an actual device".
- The page names neither the Android emulator nor the iOS simulator separately; it says this of "the emulator and simulator" together.
- No emulator or simulator number may stand for a device number. The three metrics are blocked until one fixed low-end Android phone and one iPhone are connected for 5 profile-mode runs each.
- They stay out of the checks until then. Web bytes and app size still go ahead in slice 12.

### Still open

- Repeat the LCP runs of an unchanged build on the CI runner, to decide whether a tighter relative ceiling is stable. The absolute limit blocks meanwhile.
- Pick and connect the two real devices for the Flutter half.
- The Vite scaffold's counter button proves the INP check; each project names its own control journeys.

Sources:
- [Lighthouse throttling](https://github.com/GoogleChrome/lighthouse/blob/main/docs/throttling.md)
- [web.dev: Web Vitals](https://web.dev/articles/vitals) (good limits: LCP 2.5 s, INP 200 ms, CLS 0.1)
- [web.dev: INP](https://web.dev/articles/inp)
- [Event Timing](https://w3c.github.io/event-timing/)
- [Flutter build modes](https://docs.flutter.dev/testing/build-modes)
