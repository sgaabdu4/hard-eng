# Branch checks

These rules read the branch's commits, from the branch point to the tip. `check` and CI run them. `check --quick` skips them; the Stop hook runs that quick form. A branch whose plan set is empty is not judged by them. A pass is kept in the git folder for its commit, base tip and plan text; a repeat `check` at that state, with no other uncommitted change, skips them. Plan and build so that each rule holds.

A test or screen change never fails when its commit is older than the rules. Plan and mock lines in older commits still count. Mock first judges the first newer screen change. Older means that its author date is before the commit date of the commit in this project's history that added `.hooks/plan_order.py`. A rebase keeps author dates.

## Terms

- Plan set = each plan that the branch adds or changes, and the parent of each.
- Named test = a `path::test` name in an acceptance row of a plan at the branch tip. The test name is the part after the last `::`, without a `[case]` end.
- Added test = a commit adds a line that holds the test name, as a whole word, to the file at `path`, and removes no such line from it.
- Filled row = an acceptance row with no `[TODO:` in it.
- Rows commit = the first commit where the plan has a filled row. When the plan at the branch point has a filled row, the rows commit is the branch point.
- Screen change = a commit that changes a `ui_paths` file in a way that the visible-change test of the [`ship` UI evidence check](../../he-ship/references/checks.md#ui-evidence-in-the-pr) counts. A test file never counts. If you cannot tell, commit the mock lines first.

## Order

- Plan first: `check` fails a plan when one of its named tests is added in its rows commit or before it. When several plans of the set name a test, only the plan with the earliest rows commit is judged for it. Rows at the branch point are the earliest.
  - Fails: one commit adds the plan, with a row that ends `→ tests/test_cart.py::test_total`, and adds `test_total`.
  - Fails: commit 1 adds the plan with only `[TODO:` rows; commit 2 fills the rows and adds `test_total`.
  - Passes: commit 1 adds the plan with filled rows; commit 2 adds `test_total`.
  - Passes: after the rows commit, a commit adds a new row and its test together.
- Mock first: when the branch has a screen change, `check` fails it unless one plan of the plan set holds two lines in commits before the commit of the first screen change. The lines are a `Proposed:` line and a `Mock approval:` line, in the forms that follow. One commit or two may add them, in any order. Lines that a plan of the plan set holds at the branch point count too. Keep one `Mock approval:` line; for a new answer, replace it.
  - `Proposed: ![Proposed](<image path>)`, with any alt text. Commit this line; keep the image file in a git-ignored folder of the worktree where `check` runs. The path is from the repository root or from the plan's folder.
  - Human-loop: `Mock approval: Human-loop — "<the person's answer, word for word>" (<place>)`.
  - Autonomous: `Mock approval: Autonomous — "<the user's words that grant autonomous work>" (<place>)`.
  - Fails: commit 1 changes the markup of `src/Cart.tsx`; commit 2 adds the two lines.
  - Passes: commit 1 adds the two lines; commit 2 changes `src/Cart.tsx`.
  - Passes: a commit changes only `src/Cart.test.tsx`.
- `check` does not count a line that still holds `[TODO:`. It cannot tell a copied placeholder from real words, so write the real words.
- Autonomous form: this judges each plan of the plan set whose `Proposed:` or `Mock approval:` lines the branch adds or edits; a mock that the branch reuses unchanged from the branch point is skipped. When such a plan's last `Mock approval:` line at the tip is in the Autonomous form and the branch changes any `ui_paths` file, test files included, `check` on the local machine also needs the `Proposed:` image file in this worktree, with a `look` record of its current bytes that fails no rule on that image. When the `ui_paths` files that the branch changes, from the branch point to the tip, hold a `.css`, `.scss`, `.less`, `.html`, `.vue`, `.svelte`, `.astro`, `.jsx`, `.tsx`, `.js` or `.ts` file, test files included, the image must be a capture file that `browser measure` writes, of the app or of an HTML mock, and its measure record must list no finding. After a fix to the image, run `browser measure` and `look` again. The failure message gives the steps. CI skips the Autonomous form.
- Exempt: `check` skips Mock first and the Autonomous form for the whole branch, also for screen changes of other plans, when, at the tip, a plan of the plan set has the `N/A — unchanged:` line of the [ship checks](../../he-ship/references/checks.md#ui-evidence-in-the-pr) as its whole `ux_reference` body. A `check` run before the tip holds it judges Mock first as usual. `ship` proves that the screens look the same.
