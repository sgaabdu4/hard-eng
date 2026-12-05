# Next wave: one picture identity, a PR hook that reads like bash, and the mutation report in CI

Status: Ready

## Outcome + scope

Issues #888, #890 and #889 are fixed on one branch. `look` tells which screen a picture shows in one place; the PR text hook reads ANSI-C quotes, heredocs and line joins as bash does; and under `pre_push_checks: "ci"` the push runs only the commit secret scan while the mutation report runs in the CI tests job. Non-goals: other look carry rules, the merge guard's own reading, and the CI workflow layout.

## Sources + coverage

Sources: issue #888 body read in full; issue #889 body read in full; issue #890 body read in full; the coordinator's builder brief read in full.
Reviewer: N/A — the coordinator runs the independent review after this build; the builder runs no challenge or look.

- #888 one owner for picture identity: In scope — "`earlier_findings` and `ends_of` call one owner"
- #888 the four issue cases: In scope — "one test per row of the answer table"
- #890 ANSI-C quote hides a write: In scope — "an ANSI-C quote cannot hide a later PR write"
- #890 heredoc and line-join false refusals: In scope — "a heredoc body or a joined comment that only mentions `gh pr edit` passes"
- #889 push runs only the secret scan under "ci": In scope — "under "ci" the push runs only the commit secret scan"
- #889 mutation report in the CI tests job: In scope — "the CI tests job prints the mutation report once per package"
- #889 `testing.md` points to the CI run: In scope — "`testing.md` points to the survivors in the PR's CI run"

## Repository context

Owners: `.hooks/look_pictures.py` (new: `Pictures`, the picture identity), `.hooks/look_records.py` (look records and earlier findings), `.hooks/look_ends.py` (closing reads), `.hooks/look_dispute.py` (`frame_routes`), `.hooks/pr_create_check.py` (PR text hook), `.hooks/ship_actions.py` (pre-push), `.hooks/gate_runner.py` (`check`), `.hooks/mutation.py` (report).
Same cause: #888 has three route lookups: `ends_of` (digest only), `earlier_findings` (file name only) and `look_dispute.frame_routes` (file name and digest). The first two now call `look_pictures.Pictures`, and `frame_routes` moves into it. `_recorded_routes` in `look_records.py` stays: it picks the Decision lines for the input key of each image and has only digests, and a change there changes the stored keys of every record. #890: `_bash_view` already drops comments as bash does; it now also reads joins, ANSI-C quotes and heredocs. #889: `push_checks` and `check_pushes` hold the only local mutation run.
Single source: picture identity → `look_pictures.Pictures`; searched `.hooks` for `browser_record_files` route reads and `"picture"`. The bash reading of the PR hook → `pr_create_check._bash_view`. The mutation limit → `pre_push_mutation_seconds` in the base policy.

### #888 answer table

A picture is its file name and the route of its capture. A stored entry has file f, digest D and maybe a stored route s (from its `picture`).

| Stored entry or new capture | Capture records now | Route |
| --- | --- | --- |
| Routed or released-writer entry | a record of f with D | that record's route; s is ignored |
| Any entry; f has a record of other bytes | D is also captured under another name | none (fallback) |
| Any entry; f has a record of other bytes | D has no capture | s |
| Renamed copy (f has no record) | the captures of D name one route | that route |
| Renamed copy (f has no record) | the captures of D name two or more routes | none (fallback) |
| Routed or released-writer entry | no capture of D, no record of f | s |
| Route-less or bare entry | no capture of D | none (fallback) |
| New capture, same name | a record of f with D | that record's route |
| New capture, same bytes as a capture of another route | a record of f with D | its own record's route |
| New picture with no capture record | none | none (fallback) |

Match: the same file and the same route is a match. The same file where one side has no route is a fallback match, used only when no record holds a match, in any record order. The newest record at the best level decides the carry. A read entry that matches makes a closing read. A route of an empty string counts as no route.

## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: The coordinator's builder brief authorizes the build and local commits; no push, PR or merge here.

## Acceptance + steps

- [ ] Same name, two routes (#888 case 1): no carry, open read → `tests/test_look_pictures.py`
- [ ] Same bytes, two routes, released-writer entries (#888 case 2): the finding comes back, closing read → `tests/test_look_pictures.py`
- [ ] Recaptured name whose old bytes another route still holds: the finding comes back as a fallback → `tests/test_look_pictures.py`
- [ ] Renamed copy reused for another route (#888 case 3): no carry, open read → `tests/test_look_pictures.py`
- [ ] Renamed copy whose bytes name two routes: fallback match → `tests/test_look_pictures.py`
- [ ] Route-less or bare clean record under the name of a routed finding (#888 case 4), in both record orders: the finding comes back, closing read → `tests/test_look_pictures.py`
- [ ] Route-less or bare entry alone: fallback match → `tests/test_look_pictures.py`
- [ ] New picture with no capture record under a routed entry's name: fallback match → `tests/test_look_pictures.py`
- [ ] The dispute reads the route of a frame from `Pictures` → `tests/test_look_dispute.py`
- [ ] An ANSI-C quote cannot hide a later PR write (#890 case 1) → `tests/test_pr_create_check.py`
- [ ] A heredoc body or a joined comment that only mentions `gh pr edit` passes (#890 cases 2 and 3); a heredoc that bash runs is still refused → `tests/test_pr_create_check.py`
- [ ] The PR hook is no slower → timing below
- [ ] Under "ci" the push runs only the commit secret scan → `tests/test_push_check.py`
- [ ] The CI tests job prints the mutation report once per package after its gates pass, never changes the exit code, and stops before the job limit → `tests/test_mutation.py`
- [ ] `testing.md` points to the survivors in the PR's CI run → `tests/test_skill_links.py`

## Baseline + execution

Result: Pending
Evidence: Pending
Execution: One builder, slices in order 888, 890, 889, one commit or more per slice.

## Risks + recovery

A capture record is overwritten when a screen is captured again under the same name, so the table falls back to the stored route. Two pictures with the same bytes whose records are both gone keep the released writer's route; that is a stated limit.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Pending
Evidence: Pending
E2E: N/A — hook and CLI behavior, proved by the focused tests that run the real commands.
Real service: N/A — no service is called.
