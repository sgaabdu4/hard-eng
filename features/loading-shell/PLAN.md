# Loading states: the early shell

Status: Complete

## Outcome + scope

The whole-project UI check names a client-rendered web app whose HTML entry shows nothing before the app's code runs (#1201 check 2, source form), and `browser capture` and `browser measure` wait while the page shows its early shell, so they never read the shell as the app (#1201 comment of 12 Dec on the early shell); per-route frames, realistic data (check 4) and outside test data are not built here.
Journeys: N/A — Hard Eng is a command-line gate with no screens; the change adds one whole-project finding and one wait in the browser commands.

## Sources + coverage

Sources: issue #1201 read in full, comments included; coordinator task message of 12 Dec 2026 (next batch) read in full; coordinator answer of 12 Dec 2026 (shell wait and check 2 on c6239c58c, check 4 waits, build nothing for outside test data) read in full; coordinator's common builder brief of 12 Dec 2026 read in full.
Reviewer: N/A — the sources are one issue and three short messages; the closing `challenge` round reads the change.
Deliverables: None

- #1201 Rule 3, no blank screen before the app's code runs: In scope — An HTML entry that shows nothing before the code runs fails
- #1201 Check 2, a prerendered shell in the build: In scope — An HTML entry that shows nothing before the code runs fails
- #1201 comment, the shell carries one marker that the app removes, and Hard Eng's capture and measure wait until it is gone: In scope — Capture and measure wait while the early shell is on the page
- #1201 comment, a capture that reads a page while the marker is still there is a fault: In scope — A page that keeps its early shell past the settle limit keeps no image
- Every installed project kind (React, Vue or Svelte single-page apps, Next.js, Flutter): In scope — one red and one fixed fixture per web kind
- #1201 Check 2, each route in the router has its own shell: Proposal — not built: a hand-written route list cannot be read without running the app, and no build may run in a hook; the browser check of each captured route (blank-before-code) judges it at run time; yes — coordinator, task message of 12 Dec 2026 ("go ahead with the shell-marker wait and check 2 on c6239c58c now")
- #1201 Check 4, realistic data: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003, coordinator answer of 12 Dec 2026: check 4 waits for slot 8)
- #1201 related lesson, outside test data: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003, coordinator answer of 12 Dec 2026: build nothing more and report it); test retries are already refused by `.hooks/retry_forms.py`
- Old findings at an update: In scope — Old shell findings are recorded and an added one still fails
- No client names anywhere: In scope — No client or project name, local path or project revision appears in code, tests, plans or PR text

## Repository context

Owners: `.hooks/ui_whole.py::ui_findings_whole` (whole-project UI findings; old ones pass through `.hooks/debt_rules.py::recorded_rules`); `.hooks/ui_requests.py::settle_script` (the capture's wait after the load event); `.hooks/browser.py::capture_page` and `::measure`. New module `.hooks/ui_shell.py` owns the early-shell mark, the source rule and the wait; the owners get one call each.
Same cause: N/A — new check rules, not a bug fix; no earlier HTML-entry or shell check exists (searched `.hooks` for index.html, prerender, `#root` and shell).
Single source: the shell mark `data-early-shell` and the wait live only in `.hooks/ui_shell.py`; the settle script reads the mark from it; searched `.hooks/ui_*.py`, `.hooks/browser*.py` and `.agents/skills/e2e/references/browser.md`.

## Decisions + authorization

Blockers: None
Decision: an HTML entry is a tracked `.html` file, outside test, `public/` and build folders, that loads a module script or Flutter's `flutter_bootstrap.js` or `flutter.js`. It shows nothing when its body, without scripts, styles, templates, `noscript` and comments, holds no text and no element other than empty ones. A body with a server outlet comment, or a package that depends on a known prerender tool (vite-ssg, vite-react-ssg, vite-prerender-plugin, vike, vite-plugin-ssr, react-snap), passes.
Decision: the mark is the attribute `data-early-shell` on the shell element; the app removes the attribute or the element when it takes over. The name is new, so no installed app means something else by it.
Decision: a page that still has the mark when the settle limit ends keeps no image, like a blank page; this is a refusal of that capture, not a measure finding, so no installed project gets a new finding from it.
Authority: Autonomous — coordinator's common builder brief of 12 Dec 2026: "You build; the coordinator merges." and "Do not merge and do not watch the PR."; coordinator answer of 12 Dec 2026: "go ahead with the shell-marker wait and check 2 on c6239c58c now".

## Acceptance + steps

- [x] Logic: An HTML entry that shows nothing before the code runs fails, one red and one fixed fixture per web kind: React with `#root`, Vue and Svelte with `#app`, Flutter web; a static shell passes (#1201 Rule 3, Check 2) → `tests/test_ui_shell.py::test_an_entry_that_shows_nothing_fails`
- [x] Logic: A server outlet comment, a known prerender tool, a Next.js app with no HTML entry, a `public/` or build-output page and a plain HTML page with no app script pass (#1201 Rule 3: server-rendered routes already meet it) → `tests/test_ui_shell.py::test_rendered_and_plain_pages_pass`
- [x] Logic: Hidden markup (nested too), an empty custom-element mount, a prerender tool only in a workspace root above the app's own package and an authored entry under `static/` do not count as a shell, an entry with no `<body>` tag is read, and a commented-out loader or one moved to `data-src` is no app entry (first and second review rounds) → `tests/test_ui_shell.py::test_hidden_markup_and_other_packages_do_not_count_as_a_shell` + `tests/test_ui_shell.py::test_rendered_and_plain_pages_pass`
- [x] Logic: A new Vite or Flutter project shows its starter screen in the HTML entry before the code runs, and the app removes it when it takes over (first review round: a project that Hard Eng creates must pass its own rule) → `tests/test_new_project.py::test_a_new_vite_project_meets_the_whole_project_ui_rule_once_ui_paths_are_set` + `tests/test_new_project.py::test_a_new_flutter_web_entry_shows_the_starter_screen_before_the_code_runs`
- [x] Logic: The whole-project UI check reports the finding through one call, and old shell findings are recorded and an added one still fails (owner rule: an update never changes what blocks a PR) → `tests/test_ui_shell.py::test_old_shell_findings_are_recorded_and_an_added_one_still_fails`
- [x] Capture and measure wait while the early shell is on the page: a page whose app removes the mark after a delay is captured and measured as the app (#1201 comment) → `tests/test_ui_shell_browser.py::test_capture_waits_for_the_app` + `tests/test_ui_shell_browser.py::test_measure_waits_for_the_app`
- [x] A page that keeps its early shell past the settle limit keeps no image, and a page with no mark does not wait (#1201 comment) → `tests/test_ui_shell_browser.py::test_a_page_that_keeps_its_shell_keeps_no_image`
- [x] Logic: No client or project name, local path or project revision appears in code, tests, plans or PR text → N/A — no test proves an absence; a search of the branch diff and the PR text for the name of each local installed project finds none, and `pr-text` passes

## Baseline + execution

Result: Passed
Evidence: branch `fix/loading-shell` from c6239c58c; a read-only scan of the 32 local installed checkouts with UI paths found 14 HTML entries that show nothing (3 separate apps; the rest are copies of one) and 3 Flutter web entries (2 separate apps), all empty bodies.
Execution: one builder (this session); each code-defect review runs through `challenge`.

## Risks + recovery

- Risk: an app that paints its shell only with CSS on an empty mount is named. Recovery: none in the read-only scan; it is a stated limit.
- Risk: the wait adds time to every capture. Recovery: it is one condition in the existing settle loop; a page with no mark adds no wait.
- Limits: per-route frames are judged only by the browser check on captured routes; a custom prerender script is not recognized, so its app is named while its HTML entry is empty (true for any route that falls back to that entry).

Review declined: .hooks/browser.py:565 .hooks/browser.py:730 tests/test_ui_shell_browser.py:65 a refused capture leaves an earlier image set of the same name in place :: every capture refusal (blank page, HTTP error, sign-in page) keeps an earlier set the same way; an earlier set is judged by its own record and commit (`capture_fresh.capture_current`), so it is no new fault of the shell wait, and a change to how all refusals clear old sets is outside this step.
Review declined: .hooks/ui_requests.py:87 a shell that clears between the end of the settle loop and the next browser command is accepted :: the refusal exists so that no capture reads the shell; a shell that is gone when the capture reads the page means the image shows the app, which is the outcome, so the short handoff needs no second marker state in the settle result.

## ux_reference

N/A — no screen change; Hard Eng is a command-line gate.

## Verification

Result: Passed
Evidence: 2026-12-13 on this branch. Red first: the tests were committed before each fix; on those commits the source tests failed on import, then 8 and 3 new rows failed, and the browser tests failed on the app row, the kept-shell row and the late take-over row (each run in a throwaway checkout). Green at a8af586a3: `tests/test_ui_shell.py` and `tests/test_new_project.py` 48 passed; `tests/test_ui_shell_browser.py` 5 passed; the reader tests of the changed files (`test_browser.py`, `test_new_project.py`, `test_skill_links.py`, `test_agent_doc_cases.py`, `test_ui_text_rows.py` and the shell tests) 193 passed; the 49 test files that reach the whole-project check 2154 passed in three groups at 264fe4b03. Real copies: the rule names 17 HTML entries in 5 separate apps of the 32 local installed checkouts, each with an empty body; the parser rewrite and the tokenizer that replaced it each name the same 17, on the same lines. After the tokenizer: `tests/test_ui_shell.py` and `tests/test_new_project.py` 48 passed; vulture no longer names the parser callbacks. Semgrep `performance.yaml` on the 4 changed hook files: 0 findings. `hook_work.py --base origin/develop`: counts head <= base: yes for pre-push, session and guard; CPU inside the control band for pre-push and guard, not for session while the Mac ran other jobs (load average over 200), with equal counts; the stop hook had nothing to check. ruff, ruff format and pyrefly: clean on every changed file. Privacy: the diff, commit messages and PR text name no local installed project and hold no local path (only the generic words "capture" and "decimate" match). Independent review: round 1 (11 items: 9 fixed, 2 declined), round 2 (4 items: 3 fixed, 1 declined), round 3 clean at a8af586a3.
E2E: N/A — no user journey; the browser tests drive local test pages.
Real service: N/A — no outside service is called.
AI calls: N/A — no AI call.
Retro: (1) My first wait read the wait script's reply as JSON twice → None — the first browser run showed it and the fix came before the first commit of code. (2) The first review found that a project Hard Eng creates would fail the new rule → `tests/test_new_project.py::test_a_new_vite_project_meets_the_whole_project_ui_rule_once_ui_paths_are_set` and `::test_a_new_flutter_web_entry_shows_the_starter_screen_before_the_code_runs`; the owner is Code Review's review method, which found it. (3) Pattern matching of HTML missed nested hidden markup, `data-src` loaders and entries with no body tag → `tests/test_ui_shell.py::test_hidden_markup_and_other_packages_do_not_count_as_a_shell`; a tokenizer with an open-tag stack replaced the patterns. (4) A measure row without the mark failed only under load, because the app took over before measure read it → None — the measure test now checks only the marked page; the capture rows still prove that a page with no mark does not wait. (5) Two long test runs hit the 30-minute background limit → None — later runs used a two-hour limit and three groups. (6) The parser class kept its callbacks as methods that only the standard library calls, so the dead-code gate named them as unused → None — the Complete gate caught it; a tokenizer loop with no callback methods replaced the class.

Delivery target: Merge
Delivery: Pending — required remote proof.
