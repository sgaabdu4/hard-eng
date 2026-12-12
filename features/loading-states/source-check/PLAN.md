# Loading states, step 1: the source check

Status: Complete
Parent: features/loading-states/PLAN.md

## Outcome + scope

The whole-project UI check refuses Loading text, a loading branch that shows no skeleton (text only, a bare spinner or nothing) and a loading branch that drops or wraps the static frame, in React, Vue and Svelte single-page apps, Next.js and Flutter (#1201 check 1); the build and browser checks are later steps of the parent.
Journeys: N/A — Hard Eng is a command-line gate with no screens; the change adds findings to the existing whole-project UI check.

## Sources + coverage

Sources: issue #1201 read in full, comments included; coordinator task message of 12 Dec 2026 read in full; coordinator message with the owner's words on any skeleton form read in full; coordinator's common builder brief of 12 Dec 2026 read in full.
Reviewer: the second reader of the parent plan read this plan too; its items for this step are repaired here (placeholder shapes pass in code, text-only and bare-spinner proof, the action-state exception as a Proposal row, authority words, the privacy and one-call rows); see the parent's Reviewer line for the rest.
Deliverables: None

- #1201 Rule 1, no Loading text: In scope — A visible Loading string fails
- #1201 Check 1, a skeleton in each loading state: In scope — A loading branch that shows no skeleton fails
- Owner's words via the coordinator: "When loading it needs to be some kind of form of skeleton. Could be any type of skeleton but some kind of skeleton shouldn't have this loading text.": In scope — Any skeleton form passes
- #1201 Rule 2, skeletons only on parts that wait for data: In scope — A loading branch that drops or wraps the static frame fails
- Every installed project kind (React, Vue or Svelte single-page apps, Next.js, Flutter): In scope — one red and one fixed fixture per kind
- Coordinator task message: "Put it in a new module beside the UI source checks; touch the existing owner only to call it.": In scope — The whole-project UI check reports the new findings through one call
- No client names anywhere: In scope — No client or project name, local path or project revision appears in code, tests, plans or PR text

## Repository context

Owners: `.hooks/ui_whole.py::ui_findings_whole` (whole-project UI findings, called by `.hooks/whole_project.py::ui_hits`; old findings pass through `.hooks/debt_rules.py::recorded_rules`); `.hooks/ui_exempt.py` (`STRING`); `.hooks/ui_audit_rules.py` (`blanked`, `line_of`). New module `.hooks/ui_loading.py` beside them; `ui_whole.py` gets one call.
Same cause: N/A — a new rule, not a bug fix; no earlier Loading-text or skeleton check exists (searched `.hooks` for skeleton, Loading and prerender).
Single source: the loading words, skeleton marks and frame names live only in `.hooks/ui_loading.py`; searched `.hooks/ui_*.py`, `.hooks/ui_flash.py` and `.agents/skills/he-plan/references/ux.md`; `ui_flash.py` judges drawn frames in a browser, not source, so it is no copy.

## Decisions + authorization

Blockers: None
Decision: a loading branch is one of these syntax forms: a ternary (either arm, by the sense of its condition), `&&` or early `if (...) return` whose condition names a loading or pending state or compares a value with "loading" (or "pending" under a status, state, view, step or phase name); `<Suspense fallback>` and `<React.Suspense fallback>` with markup, `null` or a string; a Next.js `app/**/loading.tsx`, `.jsx` or `.js` whatever its words; a Vue `v-if`, `v-else-if` or `v-show` with a loading condition in either quote, or a `#fallback` slot inside `<Suspense>`; a Svelte `{#await}` pending block or `{#if}` with a loading condition, nested blocks included; a Flutter `AsyncLoading()` case, `loading: () =>` callback or early return of a widget. A condition that mixes a loading flag with `||`, or negates one inside `&&` or `||`, is skipped, since its arm also shows when nothing loads. A skeleton is any skeleton, shimmer or `animate-pulse` mark outside comments in the branch or in a part it shows (an import alias is followed), followed two parts deep; `animate-pulse` on a busy part does not count; placeholder shapes are plain tags with a class or style, no text and no value child. `aria-label`, Flutter semantics labels and log calls are not screen text, so they pass. A busy mark inside a button, or a busy mark that swaps with a button, is an action state and passes; a branch that hides a button while it loads is still a loading branch.
Decision: busy marks on actions (a spinner inside a button, or a spinner that swaps with a button) are an action state, not a content load, so they pass.
Decision: old findings in installed projects pass through the debt record, so an update records them and only added lines block.
Authority: Autonomous — coordinator's common builder brief of 12 Dec 2026: "You build; the coordinator merges." and "Do not merge and do not watch the PR."; coordinator task message: "Order of work: 1. Source check ...".

## Acceptance + steps

- [x] Logic: A visible Loading string fails: a string literal or markup text that starts with the word Loading, a text that ends in "loading..." or "loading…", and an `.arb` value that starts with Loading; lower-case state values, names such as `isLoading`, comments and `aria-label` values pass (#1201 Rule 1) → `tests/test_ui_loading.py::test_visible_loading_text_fails_and_names_pass`
- [x] Logic: A loading branch that shows no skeleton fails, one red and one fixed fixture per kind: React single-page app, Vue, Svelte, Next.js `loading.tsx`, Flutter (#1201 Rule 1, Check 1); a loading part from another file passes when it uses a skeleton → `tests/test_ui_loading.py::test_loading_branch_needs_a_skeleton` + `tests/test_ui_loading.py::test_a_loading_part_defined_in_another_file_passes_when_it_uses_a_skeleton`
- [x] Logic: Any skeleton form passes: a part defined in the same file, placeholder shapes (plain tags with no text, `animate-pulse`, a skeleton class) and a shimmer; text only, a bare spinner, a part with no skeleton and a branch that shows nothing (`null`, `fallback={null}`) fail (owner's words via the coordinator) → `tests/test_ui_loading.py::test_any_skeleton_form_passes_and_nothing_fails`
- [x] Logic: A busy mark inside a button, a spinner that swaps with a button, a `fallback` prop of a part that is not Suspense, a Flutter listener's `case AsyncLoading(): return;`, a state name that only starts with pending and a pending value compared with null are no loading branch (found in the read-only run on installed projects) → `tests/test_ui_loading.py::test_action_states_and_other_fallbacks_are_no_loading_branch`
- [x] Logic: A loading branch that drops or wraps the static frame fails: an early loading return in a component whose main return holds the frame, and a skeleton wrapper around the frame (#1201 Rule 2) → `tests/test_ui_loading.py::test_loading_branch_keeps_static_frame`
- [x] Logic: The forms the second review found are read, each with its exact count: a Next.js loading file with no loading word, string and `React.Suspense` fallbacks, negated, compound and string ternary arms, a frame kept only in part or only in the loaded arm, Vue single quotes and Suspense-only fallbacks, Svelte nested blocks, marks in comments, a pulse on a busy part, empty and text shapes, wrappers around the frame, Flutter state values, a spinner swapped for a button, log text, an ellipsis inside a sentence, test-folder `.arb` files, mixed flags and an import alias (second review round and the read-only run on installed projects) → `tests/test_ui_loading.py::test_review_forms`
- [x] Logic: The whole-project UI check reports the new findings through one call in `ui_whole.ui_findings_whole` (#1201 Check 1) → `tests/test_ui_loading.py::test_whole_project_reports_loading_findings`
- [x] Logic: No client or project name, local path or project revision appears in code, tests, plans or PR text → N/A — no test proves an absence; a search of the branch diff and the PR text for the name of each local installed project found none, and `pr-text` passes
- [x] Logic: Old findings are recorded and an added one still fails: the record step's rule table holds the old findings, the rule check then lists none of them, and an added Loading line is still listed (owner rule: an update never changes what blocks a PR) → `tests/test_ui_loading.py::test_old_loading_findings_are_recorded_and_an_added_one_still_fails`

## Baseline + execution

Result: Passed
Evidence: see the parent plan's baseline.
Execution: one builder (this session); research subagent for check 2 facts; second reader of the plans.

## Risks + recovery

- Risk: false findings in installed projects from a loose branch match. Recovery: only the listed syntax forms count; a read-only run on 30 local installed checkouts with UI paths judged samples by hand and added six pass forms.
- Risk: new whole-project findings block installed projects at update. Recovery: they pass through `recorded_rules`, so an update records them as old findings.
- Limits: a loading state named another way (for example `!data`) is not read; `!isLoading && <X />` is not read; string tables in `.ts` files and locale JSON files other than `.arb` are not read; a part is followed by its bare name across the project, so two parts with one name can pass; commented-out branches are read; in Flutter, plain placeholder shapes need a skeleton or shimmer mark (on the web, plain tags with no text pass); a part passes when any of its states can show a skeleton, since props are not followed; a flag named loading or pending that means something else (for example a selection looked up in a set) is read as a load, and a rename fixes it; an early return is judged only when its function also returns markup; a frame in a Vue `v-else`, a Svelte `{:else}`, Suspense children or a loaded Flutter arm is compared only by the browser check; a Dart state class of a project's own returned from a loading branch reads as a widget; these stay on #1201 (parent plan, Rule 1 limits row).

Review declined: .hooks/ui_loading.py:292 an `aria-label={` or `semanticsLabel:` value on the next line loses its exemption :: a search of the 32 local installed checkouts for a label attribute followed on the next line by a Loading string found none, so normal work does not meet it.
Review declined: .hooks/ui_loading.py:416 .hooks/ui_loading.py:255 tests/test_ui_loading.py:475 recorded debt can cover a new finding of the same rule in the same file :: forms are line-normalized for every rule by `.hooks/debt_rules.py`, by design for all gates; a change to how debt forms match is outside this check and applies to every rule.
Review declined: .hooks/ui_loading.py:28 remove `.astro` from the source check :: Rule 1 covers every UI loading state, and an Astro template shows its text on screen like any other markup file.
Review declined: .hooks/ui_whole.py:449 .hooks/ui_whole.py:467 AGENTS.override.md:17 the pre-push path imports `ui_loading` and compiles its patterns :: `hook_work.py --base origin/develop` at head 7a01a23, after every source-check change including the no-data and default-import patterns, reads "counts head <= base: yes" and "CPU difference inside the control band: yes" for pre-push, session and guard, so the hook does no added work by the project's own measure; it is rerun at the final head.
Review declined: .hooks/ui_loading.py:305 .hooks/ui_loading.py:314 an early `return "Please wait"` and an early `return null` before `return rows.map(...)` pass :: an early return is judged only when its function also returns markup, because a hook or helper with the same shape returns data, not a screen; this is a documented limit of the syntax read.
Review declined: .hooks/ui_loading.py:360 .hooks/ui_loading.py:377 .hooks/ui_loading.py:284 .hooks/ui_loading.py:327 a frame in a Vue `v-else`, a Svelte `{:else}`, Suspense children or a loaded Flutter arm is not compared with the loading branch :: the source rule compares the frame for early returns and ternaries; the browser check (step browser-check) compares the drawn frame of every captured page from loading to loaded, which covers these forms at run time.
Review declined: .hooks/ui_loading.py:68 .hooks/ui_loading.py:326 a Dart provider that returns its own state class such as `OrdersPending()` from a loading branch reads as a widget :: Riverpod's own state values (`AsyncLoading`, `AsyncValue`, `AsyncData`, `AsyncError`) are excluded; a custom state class needs the type checker to tell it from a widget, so it is a documented limit, and a rename or an `AsyncLoading` value avoids it.
Review declined: .hooks/ui_loading.py:55 .hooks/ui_loading.py:183 `isLoading || !navigator.onLine` reads as a loading branch :: a search of the 32 local installed checkouts for a loading flag joined by `||` to a negated `is`, `has`, `can` or `navigator.` flag found 2 hits, both one effect guard in a hook that renders nothing, so no screen branch meets it; this is outside the heuristic's reach in real code.
Review declined: .hooks/ui_loading.py:105 .hooks/ui_loading.py:550 a default import with named imports, or an anonymous default export, loses the skeleton part :: the same search found 0 default-plus-named imports of a skeleton, placeholder or shimmer part and 0 anonymous default exports with a skeleton mark.
Review declined: .hooks/ui_loading.py:28 tests/test_ui_loading.py:459 a log call whose object argument holds a quoted value reads its Loading message as screen text :: the same search found 0 such log calls.
Review declined: .hooks/ui_loading.py:92 tests/test_ui_loading.py:484 a non-Next app's `src/app/**/loading.jsx` reads as a route fallback :: the same search found 0 such files in a project without a Next.js config.
Review declined: .hooks/ui_loading.py:415 a Vue or Svelte branch whose whole button holds the spinner is refused :: the same search found 0 such branches.
Review declined: .hooks/ui_loading.py:256 .hooks/ui_loading.py:303 .hooks/ui_loading.py:216 .hooks/ui_loading.py:459 .hooks/ui_loading.py:465 .hooks/ui_loading.py:592 a returned ternary with a call arm, a chained `&&` flag, a `data-testid` busy word, a layout-only empty tag, a string child in a pulse tag or a misnamed skeleton part, and two parts of one tag pass :: each is a further syntax form of a source heuristic whose findings are recorded as debt; the browser check (step browser-check) judges the drawn loading, empty and error pages of each captured screen, which catches these at run time; the closing review rule for this change answers new source forms with declines.
Review declined: .hooks/ui_loading.py:368 an ErrorBoundary inside Suspense with its own `#default` and `#fallback` slots, or a nested Suspense, misplaces the fallback :: nested slot templates inside Suspense are rare, and the browser check judges the drawn page.
Review declined: .hooks/ui_loading.py:580 the `*Button` file rule also skips a dialog inside such a file :: a file named for a button is a button part by the project's own naming; in the read-only run the rule removed 3 findings, each a spinner inside a button part, and no dialog in a button file.

## ux_reference

N/A — no screen change; Hard Eng is a command-line gate.

## Verification

Result: Passed
Evidence: 2026-12-12 on this branch. `tests/test_ui_loading.py`: 26 passed. The focused set of 78 test files (capture, UI, look and proof tests) at f38ca52fb: 1756 passed in four groups. Read-only run on the 32 local installed checkouts with UI paths at the same code: 240 Loading-text findings, 336 loading branches with no skeleton, 2 hidden frames, at most 4.21 s wall on one project; each difference from the run before was judged by hand (13 new, all true no-data-yet branches; 4 gone, 3 spinners in button parts and 1 value ternary). `hook_work.py --base origin/develop` at 7a01a23: "counts head <= base: yes" and CPU inside the control band for pre-push, session and guard; it is rerun at the final head after the rebase. Semgrep `performance.yaml` on the 9 changed hook files: 0 findings. ruff, ruff format and pyrefly: clean on every changed file. Privacy: the branch diff, its commit messages and the PR text name no local installed project and hold no local path (the only matches are the generic word "capture" and a module name already on develop). Independent review: the closing round at 7439ee7ed raised 1 capture item, declined in the browser-check step.
E2E: N/A — no user journey; the checks run as Python functions over fixture files.
Real service: N/A — no outside service is called.
AI calls: N/A — no AI call.
Retro: (1) The read-only run on installed projects found false findings: compound and negated conditions, `hasPending` names, `pending.prop` reads, a `filter === "pending"` value, a value span read as a shape, a value ternary inside a list and a spinner inside a button part → `tests/test_ui_loading.py::test_review_forms` and `tests/test_ui_loading.py::test_action_states_and_other_fallbacks_are_no_loading_branch`; the run before each PR is the step that found them (Risks row). (2) The first test fixtures copied strings from installed projects → the publication privacy step of `.agents/skills/he-ship/references/checks.md#publication-privacy`; the fixtures now use invented strings and the old commits were squashed. (3) The second and closing independent reviews found missed forms → `tests/test_ui_loading.py::test_review_forms`; the owner is Code Review's review method, which found them. (4) ruff ISC004, a pyrefly bad return and an untyped empty list failed on the changed files → None — the static gates caught each before its commit. (5) A new test's first red run expected one finding where the case also hid the title → None — the red run showed it and the expectation names both findings. (6) The fourth review round raised 22 source forms → `tests/test_ui_loading.py::test_review_forms` for the Shimmer wrapper; the rest were declined with a search of the installed checkouts (0 screen hits each) or as forms the browser check judges at run time; the owner is Code Review's review method.

Delivery target: Merge
Delivery: Pending — required remote proof.
