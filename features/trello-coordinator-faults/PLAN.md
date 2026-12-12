# Trello coordinator faults: duplicate check on new cards, live run id on writes, and description questions

Status: Draft

## Outcome + scope

Implement the remaining parts of #1119 in the Trello coordinator CLI and command reference: `new` checks open and recently archived cards for duplicate title words or source links unless overridden with `--not-duplicate-of <card> --reason <text>`; every board write command (except `--dry-run`) requires a live `--run <id>` from `check` in the main checkout while read commands stay open to workers; and `new` refuses a description that asks a board member a question unless `--comment FILE` in the same command posts a comment tagging that member. Non-goals: re-implementing #1189 or #1197 (already merged on `origin/develop` `c6239c58c` via PR #1199), adding a new `describe` command (none exists in `trello.py`), changing hooks, growing always-loaded `SKILL.md`, or restricting read commands.
Journeys: N/A — no user-facing or cross-channel journey; this changes the Trello coordinator CLI script and its command reference.

## Sources + coverage

Sources: issue #1119, read in full; issue #1189, read in full; issue #1197, read in full; the coordinator's builder brief and common brief for this session, read in full
Reviewer: Pending
Deliverables: None

- #1119 part 1, `new` searches open and recently archived cards for same title words and source link: In scope — `new` creates a duplicate card without checking open or recently archived cards by title words or source link
- #1119 part 1, `new` refuses a likely duplicate unless `--not-duplicate-of <card> --reason <text>` is given, with the required error: In scope — refuses open and recently archived matches by title words or source link with the required error, ignores old archived cards, allows override with `--not-duplicate-of <card> --reason <text>` in one `cards/all` call
- #1119 part 2, write commands require live `--run <id>` from `check` and refuse mismatched lease or linked worktree with the required error: In scope — board write commands run without a live `--run` id from `check`
- #1119 part 2, read commands stay open to workers and `--dry-run` needs no live run: In scope — keeps `probe`, `card`, `download` and `--dry-run` open
- #1119 part 3, `new` refuses a description asking a question (`?` in a sentence naming a member) unless the same run posts a comment tagging that member: In scope — `new` accepts a description that asks a board member a question without posting a comment tagging that member
- #1119 part 3, `describe` command: Proposal — Scope part 3 to `new` only and do not add a `describe` command, because `trello.py` has no `describe` command and `update` does not edit card descriptions
- #1189, a worker with no run going is stalled now, not after 20 minutes: In scope — #1189 (worker run state and same-run resume) and #1197 (unresolved error tracker issues listed and owned) are already implemented and passing on `origin/develop`
- #1197, unresolved Sentry issues listed by `check` and owned in `handover.md`: In scope — #1189 (worker run state and same-run resume) and #1197 (unresolved error tracker issues listed and owned) are already implemented and passing on `origin/develop`
- Brief, keep always-loaded `SKILL.md` from growing and CLI contract accurate: In scope — `references/commands.md` matches the updated CLI flags and stays under the reference byte limit while `SKILL.md` does not grow
- Brief, rule-text checks (tests naming edited files, `tests/test_skill_links.py`, `biome ci .agents/skills`) and public-repo privacy: In scope — rule-text edits pass every test naming an edited file, `tests/test_skill_links.py`, and `biome ci .agents/skills`, with no private or project names or local paths in the diff
- Brief, shipping gates (`Complete` against `origin/develop`, `challenge --local` clean closing round, `pr-text --body-file`, one PR into `develop`): In scope — local Complete check against `origin/develop`, independent review (`challenge --local`) clean closing round, `pr-text --body-file`, and one PR into `develop` pass

## Repository context

Owners: `.agents/skills/trello-coordinator/scripts/trello_board/commands.py` (`new`, `guarded`, `build_parser`, `WRITE_COMMANDS`), `.agents/skills/trello-coordinator/scripts/trello_board/board.py` (duplicate matching and description-question detection), `.agents/skills/trello-coordinator/scripts/trello_board/state.py` (`live_lease`, `lease_is_live`), `.agents/skills/trello-coordinator/references/commands.md` (CLI flag contract, currently 34,724 / 36,000 bytes), `tests/test_trello_cards.py`, `tests/test_trello_health.py`, `tests/test_trello_coordinator.py`, `tests/trello_fakes.py`.
Same cause: Earlier fixes of this cause: commit `4c8e6c921` added `health.main_checkout_only` to `WRITE_COMMANDS` in `commands.py` (helped: blocked writes from linked worktrees; left main-checkout writes without a live `--run` lease open); PR #1199 (`features/coordinator-stall/PLAN.md`) fixed #1189 and #1197 completely on `origin/develop` (`c6239c58c`, helped: verified against all acceptance requirements). Searched `.agents/skills/trello-coordinator/scripts/trello_board/` for every board write path (all 10 commands in `WRITE_COMMANDS` pass through `guarded` in `commands.py`) and every path writing card `desc` (only `new` in `commands.py`; `update` writes only `name` and `due`, and no `describe` command exists).
Single source: Live-run check = `state.live_lease` (shared with `state.lease_is_live`) called from one guard in `commands.py::guarded` for all `WRITE_COMMANDS`; duplicate search and description-question detection = pure helpers in `board.py` called by `commands.new` (reusing one `GET /boards/{board}/cards/all` call for duplicate search, foreign links, and `next_number`, and reusing `config.LINK`, `board.TAG`, and `commands.member_ids`); CLI contract = `.agents/skills/trello-coordinator/references/commands.md` verified by `tests/test_trello_coordinator.py::test_cli_matches_the_reference_contract`.

## Decisions + authorization

Blockers: Second reader and three scope/verification confirmations needed before build:
1. Second reader has not run on this plan (`Reviewer: Pending`; builder brief forbids starting subagents and directs reporting the plan path, checkout path, and plan commit to the coordinator once the plan has rows).
2. Proposal needing yes: Scope part 3 to `new` only and do not add a `describe` command, because `trello.py` has no `describe` command and `update` does not edit card descriptions?
3. `Real service:` (`HE-REAL-SERVICE-RUN`): `new` widens `GET /boards/{board}/cards/all` `fields` from `name` to `name,desc,shortLink,closed,dateLastActivity` to inspect open and recently archived cards in one call; is there an approved test Trello board for a one-time read-only check, or should the real Trello run be skipped with an explicit user/coordinator sentence?
4. Writing Great Skills Reader (`AGENTS.override.md`): confirm whether the coordinator will run the Writing Great Skills Reader on the `references/commands.md` diff before the first `challenge` (builder cannot start subagents).

Handoff: Clarification
Authority: Autonomous — coordinator builder brief for this session (branch `fix/trello-coordinator-faults` from `origin/develop` `c6239c58c`, one PR into `develop` for #1119, #1189, #1197; do not merge or watch; no subagents).

Decision: `new` reuses one `GET /boards/{board}/cards/all` call (`fields=name,desc,shortLink,closed,dateLastActivity`) for duplicate search, foreign-link checks, and `next_number`, keeping the cost to one board-cards read per `new` instead of adding a separate `/search` call.
Decision: Recently archived cards = closed cards whose `dateLastActivity` is within 30 days of `state.utc_now()`; open cards are always checked; archived cards older than 30 days or lacking `dateLastActivity` are ignored.
Decision: Likely duplicate = a candidate card that shares a source URL (with non-empty path/query, stripped of trailing slash and punctuation) in title/description, OR shares the same normalized title word set (non-empty), OR has at least 2 shared non-stop title words with Jaccard similarity >= 0.6. `--not-duplicate-of <card>` (repeatable; matches `#N`, `N`, or `shortLink`) requires a non-empty `--reason <text>` and exempts only the named card(s).
Decision: Description question = `?` in a sentence (after stripping URLs via `config.LINK`) naming a board member username other than `session.own` as a whole word (with optional `@`). When triggered, `new` refuses unless `--comment FILE` is passed and tags every such member via `@<username>`, then creates the card and posts that comment (with privacy, wall, foreign-link, and needs-label checks before `POST /cards`).
Decision: Every write command (`WRITE_COMMANDS`, except `--dry-run`) requires `--run <id>` matching the live lease in the main checkout; checking main checkout and live `--run` before `claim.require` avoids network calls when a worker tries to write.

## Acceptance + steps

- [ ] Regression: `new` creates a duplicate card without checking open or recently archived cards by title words or source link → `.agents/skills/trello-coordinator/scripts/trello_board/commands.py` `.agents/skills/trello-coordinator/scripts/trello_board/board.py` `.agents/skills/trello-coordinator/references/commands.md` → `tests/test_trello_cards.py::test_new_refuses_likely_duplicate_unless_overridden_with_reason` (fails before the fix, then refuses open and recently archived matches by title words or source link with the required error, ignores old archived cards, allows override with `--not-duplicate-of <card> --reason <text>` in one `cards/all` call).
- [ ] Regression: board write commands run without a live `--run` id from `check` → `.agents/skills/trello-coordinator/scripts/trello_board/commands.py` `.agents/skills/trello-coordinator/scripts/trello_board/state.py` `.agents/skills/trello-coordinator/references/commands.md` → `tests/test_trello_health.py::test_board_writes_require_a_live_run_id_in_the_main_checkout` (fails before the fix, then refuses every command in `WRITE_COMMANDS` without a live matching `--run` or from a linked worktree with the required error, and keeps `probe`, `card`, `download` and `--dry-run` open).
- [ ] Regression: `new` accepts a description that asks a board member a question without posting a comment tagging that member → `.agents/skills/trello-coordinator/scripts/trello_board/commands.py` `.agents/skills/trello-coordinator/scripts/trello_board/board.py` `.agents/skills/trello-coordinator/references/commands.md` → `tests/test_trello_cards.py::test_new_refuses_description_question_without_tagging_comment` (fails before the fix, then refuses `?` in a sentence naming a board member unless `--comment FILE` tags every such member, ignores URLs with `?` and non-question sentences, and posts the comment with needs label/member updates when `--comment` tags them).
- [ ] Logic: `references/commands.md` matches the updated CLI flags and stays under the reference byte limit while `SKILL.md` does not grow → `tests/test_trello_coordinator.py::test_cli_matches_the_reference_contract` + `tests/test_skill_links.py` + `tests/test_look_craft.py`.
- [ ] Logic: #1189 (worker run state and same-run resume) and #1197 (unresolved error tracker issues listed and owned) are already implemented and passing on `origin/develop` (`c6239c58c`, PR #1199) → `tests/test_trello_coordinator.py::test_every_host_that_starts_workers_says_how_to_read_their_run_state` + `tests/test_trello_health.py::test_check_lists_each_open_issue_and_whether_it_came_back` + `tests/test_trello_health.py::test_an_unchanged_count_still_lists_each_open_issue`.
- [ ] Logic: rule-text edits pass every test naming an edited file, `tests/test_skill_links.py`, and `biome ci .agents/skills`, with no private or project names or local paths in the diff → N/A — verification command runs and diff inspection recorded in Verification.
- [ ] Logic: local Complete check against `origin/develop`, independent review (`challenge --local`) clean closing round, `pr-text --body-file`, and one PR into `develop` pass → N/A — shipping gate runs recorded in Verification.

## Baseline + execution

Result: Passed
Evidence: `python3 .hooks/hard-eng.py check --quick` on `c6239c58c` (`origin/develop`): 8 gates passed (dependencies-locked, annotations, format, shipped-focused-tests, lint, shipped-format, types, secrets-files), exit 0. Focused baseline Trello suite (`tests/test_trello_coordinator.py`, `tests/test_trello_board.py`, `tests/test_trello_cards.py`, `tests/test_trello_health.py`, `tests/test_trello_pictures.py`, `tests/test_trello_report.py`, `tests/test_trello_toggle.py`): 183 passed in 591.44s, exit 0.
Execution: One builder (this thread), no subagents. Commit 1: this plan with filled rows, then hand off to coordinator for second reader and blocker answers. After coordinator reply: repair plan if needed, set Ready, Commit 2: failing regression tests (`tests/test_trello_cards.py`, `tests/test_trello_health.py`), Commit 3: implementation (`state.py`, `board.py`, `commands.py`, `references/commands.md`, existing test updates), then focused checks, rule-text checks, `challenge --local` (first round + clean closing round), `check --base origin/develop --plan-stage Complete`, `pr-text --body-file`, push over HTTPS, open one PR into `develop`.

## Risks + recovery

Adding `--run <id>` to all write commands changes the CLI invocation for existing callers and tests; `--dry-run` and read commands (`probe`, `card`, `download`) stay exempt so workers and dry runs are unaffected, and `commands.md` plus the refusal message name `--run <id>` directly. False-positive duplicate refusals on similar titles are recoverable in one retry via `--not-duplicate-of <card> --reason <text>`. Revert the branch commits to restore prior behavior.

## ux_reference

N/A — no screen or visible UI changes; Trello coordinator CLI script and reference text only.

## Verification

Result: Pending
Evidence: Pending implementation and test runs.
E2E: N/A — no user-facing journey; CLI contract and board write guards are verified through the real `commands.main` entry against `FakeTrello`.
Real service: Required — Trello: one read-only `GET /boards/{board}/cards/all?fields=name,desc,shortLink,closed,dateLastActivity` check against an approved test board to confirm field shapes match `FakeTrello`.
AI calls: N/A — no AI or paid-media call is added or changed.
Retro: Pending — written at task end per HE Learn before setting `Status: Complete`.

Delivery target: Merge
Delivery: Pending — required remote proof.
