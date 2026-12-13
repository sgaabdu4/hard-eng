# Loading states: the early shell

Status: Complete

## Outcome + scope

The whole-project UI check names a client-rendered web app whose HTML entry shows nothing before the app's code runs (#1201 check 2, source form), and `browser capture` and `browser measure` wait while the page shows its early shell, so they never read the shell as the app (#1201 comment of 12 Dec on the early shell); per-route frames, realistic data (check 4) and outside test data are not built here.
Journeys: N/A — Hard Eng is a command-line gate with no screens; the change adds one whole-project finding and one wait in the browser commands.

## Sources + coverage

Sources: issue #1201 read in full, comments included; coordinator message of 12 Dec 2026 (shell marker) read in full; coordinator task message of 12 Dec 2026 (next batch) read in full; coordinator answer of 12 Dec 2026 (shell wait and check 2 on c6239c58c, check 4 waits, build nothing for outside test data) read in full; coordinator message of 12 Dec 2026 (no separate shell PR, the shell commits join #1247 with one closing review round) read in full; coordinator's common builder brief of 12 Dec 2026 read in full.
Reviewer: round 1: a second reader (Gemini 4 Neon, extra high) read only the sources and this plan, made its own item list first and returned Not ready, 17 items. 16 repaired: the shell-marker and no-separate-PR messages on this line; rows for server-rendered, statically generated and native apps (with a native-app test row), for each route's shell in the build output and signed-in role frames (judged by the browser check in the same PR), for the marker in existing projects and the project's E2E helper (both Later under the standing words), for the per-width cost, for outside test data as a report item, for the gates and the builder role; the false yes removed; a measure row for a shell that stays; sources named on every acceptance line; the privacy line widened and its name matches removed. 1 declined: Proposal rows for the detection rules, the mark name and the prerender tool list, because ADR 0003 makes how Hard Eng is built the builder's call and no source sets a rule for a client there; the tool list is a stated limit in Risks.
Deliverables: None

- #1201 Rule 3, no blank screen before the code runs, client-rendered web apps: In scope — An HTML entry that shows nothing before the code runs fails
- #1201 Rule 3, server-rendered and statically generated routes, and native apps with their launch screen: In scope — Server-rendered and statically generated routes, and native apps, pass by kind
- #1201 Check 2, source form, the HTML entry that the build copies holds the shell: In scope — An HTML entry that shows nothing before the code runs fails
- #1201 Rule 3 and Check 2, a shell for each route in the build output, signed-in routes with the role's frame too: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003; coordinator answer of 12 Dec 2026; no build runs in a hook, so the browser check of each captured route in features/loading-states/PLAN.md judges it at run time, signed-in routes through --state, in the same PR)
- #1201 comment, the shell carries one marker that the app removes, in the projects that Hard Eng creates: In scope — A new Vite or Flutter project shows its starter screen
- #1201 comment, a shell without the marker in an existing project is named: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003; coordinator shell-marker message of 12 Dec 2026: Keep it to that one wait)
- #1201 comment, Hard Eng's capture and measure wait until the marker is gone: In scope — Capture and measure wait while the early shell is on the page
- #1201 comment, a capture or test that reads a page while the marker is still there is a fault: In scope — A page that keeps its early shell past the settle limit keeps no image in capture or measure
- #1201 comment, the project's E2E open helper waits the same way: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003; coordinator shell-marker message of 12 Dec 2026: Project E2E helpers are the project's job)
- Coordinator task message, the per-width capture cost stays low and the report says it: In scope — The per-width capture cost stays low
- #1201 Check 4, realistic data: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003, coordinator answer of 12 Dec 2026: check 4 waits for slot 8)
- #1201 related lesson, outside test data, isolated test data and no retries: In scope — The report names outside test data as not built
- Coordinator task message, an update must never add blocks: In scope — old shell findings are recorded and an added one still fails
- Common builder brief, public repo: In scope — No client or project name, local path or project revision appears
- Common builder brief and coordinator task message, the gates: In scope — The gates of the common brief pass
- Common builder brief and coordinator message on the shell branch, the builder role, one PR and the report: In scope — The builder role holds

## Repository context

Owners: `.hooks/ui_whole.py::ui_findings_whole` (whole-project UI findings; old ones pass through `.hooks/debt_rules.py::recorded_rules`); `.hooks/ui_requests.py::settle_script` (the capture's wait after the load event); `.hooks/browser.py::capture_page` and `::measure`. New module `.hooks/ui_shell.py` owns the early-shell mark, the source rule and the wait; the owners get one call each.
Same cause: N/A — new check rules, not a bug fix; no earlier HTML-entry or shell check exists (searched `.hooks` for index.html, prerender, `#root` and shell).
Single source: the shell mark `data-early-shell` and the wait live only in `.hooks/ui_shell.py`; the settle script reads the mark from it; searched `.hooks/ui_*.py`, `.hooks/browser*.py` and `.agents/skills/e2e/references/browser.md`.

## Decisions + authorization

Blockers: None
Decision: an HTML entry is a tracked `.html` file, outside test, `public/` and build folders, that loads a module script or Flutter's `flutter_bootstrap.js` or `flutter.js`. It shows nothing when its body, without scripts, styles, templates, `noscript` and comments, holds no text and no element other than empty ones. A body with a server outlet comment, or a package that depends on a known prerender tool (vite-ssg, vite-react-ssg, vite-prerender-plugin, vike, vite-plugin-ssr, react-snap), passes.
Decision: the mark is the attribute `data-early-shell` on the shell element; the app removes the attribute or the element when it takes over. The name is new, so no installed app means something else by it.
Decision: a page that still has the mark when the settle limit ends keeps no image, like a blank page; this is a refusal of that capture or measure, not a finding, so no installed project gets a new finding from it.
Authority: Autonomous — coordinator's common builder brief of 12 Dec 2026: "You build; the coordinator merges." and "Do not merge and do not watch the PR."; coordinator answer of 12 Dec 2026: "go ahead with the shell-marker wait and check 2 on c6239c58c now".

## Acceptance + steps

- [x] Logic: An HTML entry that shows nothing before the code runs fails, one red and one fixed fixture per client-rendered web kind: React with `#root`, Vue and Svelte with `#app`, Flutter web; a static shell passes (#1201 Rule 3, Check 2) → `tests/test_ui_shell.py::test_an_entry_that_shows_nothing_fails`
- [x] Logic: Server-rendered and statically generated routes, and native apps, pass by kind: a server outlet comment, a known prerender tool, a Next.js app with no HTML entry, a native app with a launch screen, a `public/` or build-output page and a plain HTML page with no app script pass (#1201 Rule 3: "Server-rendered and statically generated routes already meet this; native apps meet it with their launch screen") → `tests/test_ui_shell.py::test_rendered_and_plain_pages_pass`
- [x] Logic: Hidden markup (nested too), an empty custom-element mount, a prerender tool only in a workspace root above the app's own package and an authored entry under `static/` do not count as a shell, an entry with no `<body>` tag is read, and a commented-out loader or one moved to `data-src` is no app entry (#1201 Rule 3: hidden markup shows nothing, and only a real loader runs the app's code) → `tests/test_ui_shell.py::test_hidden_markup_and_other_packages_do_not_count_as_a_shell` + `tests/test_ui_shell.py::test_rendered_and_plain_pages_pass`
- [x] Logic: A new Vite or Flutter project shows its starter screen in the HTML entry, marked with `data-early-shell`, before the code runs, and the app removes it when it takes over (#1201 Rule 3 holds for every client-rendered web app, the projects that Hard Eng creates too; #1201 comment: the shell carries one marker that the app removes) → `tests/test_new_project.py::test_a_new_vite_project_meets_the_whole_project_ui_rule_once_ui_paths_are_set` + `tests/test_new_project.py::test_a_new_flutter_web_entry_shows_the_starter_screen_before_the_code_runs`
- [x] Logic: The whole-project UI check reports the finding through one call, and old shell findings are recorded and an added one still fails (coordinator task message of 12 Dec 2026: "An update must never add blocks.") → `tests/test_ui_shell.py::test_old_shell_findings_are_recorded_and_an_added_one_still_fails`
- [x] Capture and measure wait while the early shell is on the page: a page whose app removes the mark after a delay is captured and measured as the app (#1201 comment; coordinator shell-marker message of 12 Dec 2026) → `tests/test_ui_shell_browser.py::test_capture_waits_for_the_app` + `tests/test_ui_shell_browser.py::test_measure_waits_for_the_app`
- [x] A page that keeps its early shell past the settle limit keeps no image in capture or measure (#1201 comment: "A capture or test that reads a page while the marker is still there is a fault") → `tests/test_ui_shell_browser.py::test_a_page_that_keeps_its_shell_keeps_no_image` + `tests/test_ui_shell_browser.py::test_measure_keeps_no_image_while_the_shell_stays`
- [x] The per-width capture cost stays low: the wait is one more condition in the existing settle loop, so a page with no mark adds no wait and no open, a marked page waits only until the app takes over, and the source rule opens no page (coordinator task message of 12 Dec 2026: "Keep the per-width capture cost as low as you can; say the cost in the report.") → `tests/test_ui_shell_browser.py::test_capture_waits_for_the_app` (row `no-mark-no-wait`: the shell's own text is read, so no wait ran)
- [x] The report names outside test data as not built: test retries are already refused, and a test that depends on data from outside it is not checked (#1201 related lesson; coordinator answer of 12 Dec 2026: "for outside test data, build nothing more and report it as you said") → `tests/test_comments.py::test_an_added_retry_fails_naming_file_line_and_form`; the report line is the rest of the proof
- [x] Logic: No client or project name, local path or project revision appears in code, tests, plans, commits, PRs or issues (common builder brief of 12 Dec 2026, public repo rule) → N/A — no test proves an absence; a search of the branch diff, the commit messages and the PR text for the name and local path of each local installed project finds none, and `pr-text` passes
- [x] The gates of the common brief pass: tests failed first, no suppression or allowlist entry, `ui_shell` in `known_first_party`, hook work counts head <= base, a clean `challenge` round and `Complete` against origin/develop (common builder brief of 12 Dec 2026; coordinator task message of 12 Dec 2026) → N/A — gate output; see Verification
- [x] The builder role holds: no merge, no PR watch, no work in other projects, the handover note stays current, the shell commits join PR #1247 with no separate PR, and the report gives the PR, head, check state and which #1201 parts are built (common builder brief of 12 Dec 2026; coordinator message of 12 Dec 2026: "do not open a separate PR") → N/A — the report and the PR state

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
Evidence: 2026-12-13 on this branch. Red first: the tests were committed before each fix; on those commits the source tests failed on import, then 8 and 3 new rows failed, and the browser tests failed on the app row, the kept-shell row and the late take-over row (each run in a throwaway checkout). Green at a8af586a3: `tests/test_ui_shell.py` and `tests/test_new_project.py` 48 passed; `tests/test_ui_shell_browser.py` 5 passed; the reader tests of the changed files (`test_browser.py`, `test_new_project.py`, `test_skill_links.py`, `test_agent_doc_cases.py`, `test_ui_text_rows.py` and the shell tests) 193 passed; the 49 test files that reach the whole-project check 2154 passed in three groups at 264fe4b03. Real copies: the rule names 17 HTML entries in 5 separate apps of the 32 local installed checkouts, each with an empty body; the parser rewrite and the tokenizer that replaced it each name the same 17, on the same lines. After the tokenizer: `tests/test_ui_shell.py` and `tests/test_new_project.py` 48 passed; vulture no longer names the parser callbacks. Semgrep `performance.yaml` on the 4 changed hook files: 0 findings. `hook_work.py --base origin/develop`: counts head <= base: yes for pre-push, session and guard; CPU inside the control band for pre-push and guard, not for session while the Mac ran other jobs (load average over 200), with equal counts; the stop hook had nothing to check. ruff, ruff format and pyrefly: clean on every changed file. Privacy: the diff, commit messages and PR text name no local installed project and hold no local path. After the second reader: `tests/test_ui_shell.py` 23 passed with the native-app row; `tests/test_ui_shell_browser.py` 6 passed with the measure row for a shell that stays. Independent review: round 1 (11 items: 9 fixed, 2 declined), round 2 (4 items: 3 fixed, 1 declined), round 3 clean at a8af586a3.
E2E: N/A — no user journey; the browser tests drive local test pages.
Real service: N/A — no outside service is called.
AI calls: N/A — no AI call.
Retro: (1) My first wait read the wait script's reply as JSON twice → None — the first browser run showed it and the fix came before the first commit of code. (2) The first review found that a project Hard Eng creates would fail the new rule → `tests/test_new_project.py::test_a_new_vite_project_meets_the_whole_project_ui_rule_once_ui_paths_are_set` and `::test_a_new_flutter_web_entry_shows_the_starter_screen_before_the_code_runs`; the owner is Code Review's review method, which found it. (3) Pattern matching of HTML missed nested hidden markup, `data-src` loaders and entries with no body tag → `tests/test_ui_shell.py::test_hidden_markup_and_other_packages_do_not_count_as_a_shell`; a tokenizer with an open-tag stack replaced the patterns. (4) A measure row without the mark failed only under load, because the app took over before measure read it → None — the measure test now checks only the marked page; the capture rows still prove that a page with no mark does not wait. (5) Two long test runs hit the 30-minute background limit → None — later runs used a two-hour limit and three groups. (6) The parser class kept its callbacks as methods that only the standard library calls, so the dead-code gate named them as unused → None — the Complete gate caught it; a tokenizer loop with no callback methods replaced the class.

Delivery target: Merge
Delivery: Pending — required remote proof.
