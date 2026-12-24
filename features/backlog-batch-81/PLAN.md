# Backlog batch 81: the browser install on a new machine retries a refused download and names each setup step (#1755, #1487)

Status: Complete

## Outcome + scope

A refused or lost download of the pinned headless shell is tried again inside the caller's time limit, and on a new Linux machine the first browser step names what to run for a profile that the kernel did not load, an absent AppArmor loader and missing libraries. Non-goals: the CI cache of the browser folder, helper cleanup after a failed start, and faults 5 to 8 of #1487.
Journeys: N/A — a developer command and its install step; no app screen or message flow changes.

## Sources + coverage

Sources: the coordinator's builder brief and launch message for batch 81 of 23 Dec 2026, read in full; the batch file of batch 81, read in full; issue #1755, read in full; issue #1487 with its comment, read in full
Reviewer: a second reader read only the sources and this plan. It found one missing item (stay inside `browser_engine.py` and its tests), three texts that promise more than the source (the count of tries, the empty folder, the package list), and three unclear limits. Each is repaired below. A second reader of the code found two faults, a failed `ldd` that was noted as a pass and a test that fails on a Mac; both are repaired.
Deliverables: None

- #1755, "try again after a short wait when the reply is 429 or a 5xx status, or when the connection fails, inside the total time limit": In scope — a reply 429 or 5xx, or a lost connection, is tried again after a short wait inside the time limit
- #1755, "The sha256 check stays as it is.": In scope — the sha256 check of the archive is as before
- Brief, a retry "does not retry other 4xx answers": In scope — another 4xx reply is tried one time only
- #1755, "A test that gives the fetch a refused first reply and a good second reply, and proves one install and a true error line when every try is refused.": In scope — when every try is refused, one line gives the last reason
- Brief, "Stay inside .hooks/browser_engine.py and its tests": In scope — the change stays inside `.hooks/browser_engine.py` and its tests
- Brief, "Tests use a local stand-in server, no real download.": In scope — the download tests run against a stand-in server on this machine
- #1755, "Keep the unpacked browser in the job cache": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- #1487 fault 1, "read the loaded profile list of the kernel": In scope — a profile file that the kernel did not load is refused with the root step
- #1487 fault 2, "check for the loader first and print the package to install in the same step": In scope — with no AppArmor loader, the root step first installs the `apparmor` package
- #1487 fault 3, "check the shell's library links once and print one line that names the missing libraries and the install step": In scope — missing libraries give one line that names them and the install step, before the browser starts
- #1487 fault 4, "when a start fails, stop the helper of that session": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- #1487 fault 5, the GitHub CLI version: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- #1487 fault 6, the tools that the test suite needs: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- #1487 fault 7, the pre-push hook of a fresh clone: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- #1487 fault 8, the hook work measurement on a new machine: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- Retry schedule: Proposal — at most 5 tries, with waits of 2, 4, 8 and 16 seconds; a wait that does not fit in the time limit ends the tries; no `Retry-After` reading and no random part; the last line gives the count of tries, and a failed install leaves nothing in the browsers folder; yes — user, handover prompt of 23 Dec 2026, section 2: "Decide design questions yourself."
- What a lost connection is: Proposal — refused, reset, closed or timed out connection, failed name lookup, unreachable network, a cut TLS stream and a short body; a certificate fault, a proxy tunnel refusal, a disk fault and a missing file are tried one time; yes — user, handover prompt of 23 Dec 2026, section 2: "Decide design questions yourself."
- Which kernel list is read: Proposal — the folder that the kernel keeps for each loaded profile, because a user who is not root cannot read the one-file list; when the folder list cannot be read, the profile file decides, as before; the pattern of the loaded profile is not compared; yes — user, handover prompt of 23 Dec 2026, section 2: "Decide design questions yourself."
- Library check: Proposal — the step is given only where the archive's list and `apt-get` exist; on Linux only, with `ldd`; a check that passes is noted beside the shell and not repeated for that shell, and an `ldd` that fails is not noted; the install step gives `apt-get` the package list that the shell's archive holds, and without that list or `apt-get` the line names the libraries only; yes — user, handover prompt of 23 Dec 2026, section 2: "Decide design questions yourself."

## Repository context

Owners: `.hooks/browser_engine.py` (`FETCH`, `install_shell`, `profile_current`, `root_step`); its caller `.hooks/browser.py` (`ensure_tool`, `sandbox_refusal`) is not changed.
Same cause: no earlier fix of these causes, by a search of `features/*/PLAN.md` for `install_shell`, `did not download`, `profile_current` and `apparmor`. Other places of the same kind, searched in `.hooks`: the pin mover in `tool_pins.py` also downloads the archive, and it is a maintainer command with no test job behind it, so it is not changed; no other code checks the profile or the libraries of the shell.
Single source: the download, the profile check and the root step each have one owner in `.hooks/browser_engine.py`; searched `.hooks` for another copy. The package list comes from the archive's own `deb.deps`, so Hard Eng keeps no list.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the coordinator's brief orders batch 81 up to local commits and a pull request text, with no push; the owner's handover prompt of 23 Dec 2026 says "Decide design questions yourself."

## Acceptance + steps

- [x] Regression: a reply 429 or 5xx, or a lost connection, is tried again after a short wait inside the time limit, and the shell installs one time → `tests/test_browser_install.py::test_a_refused_or_lost_download_is_tried_again`; fixed file `.hooks/browser_engine.py`
- [x] Logic: when every try is refused, one line gives the last reason; (Proposal row, retry schedule) the line also gives the count of tries, and nothing is left in the browsers folder → `tests/test_browser_install.py::test_every_refused_try_ends_with_one_true_line`
- [x] Logic: another 4xx reply is tried one time only → `tests/test_browser_install.py::test_another_refusal_is_not_tried_again`
- [x] Logic: (Proposal row, retry schedule) a wait that does not fit in the time limit is not taken → `tests/test_browser_install.py::test_no_wait_passes_the_time_limit`
- [x] Logic: the sha256 check of the archive is as before → `tests/test_browser_engine.py::test_an_archive_with_another_checksum_is_refused_and_leaves_nothing` (exists, no change)
- [x] Logic: the download tests run against a stand-in server on this machine → `tests/test_browser_install.py::test_a_refused_or_lost_download_is_tried_again`
- [x] Stated: the change stays inside `.hooks/browser_engine.py` and its tests → N/A — the list of changed files shows it
- [x] Regression: a profile file that the kernel did not load is refused with the root step, and an unreadable list leaves the file to decide → `tests/test_browser_sandbox.py::test_a_profile_that_the_kernel_did_not_load_is_refused`; fixed file `.hooks/browser_engine.py`
- [x] Regression: with no AppArmor loader, the root step first installs the `apparmor` package, and after that step the browser is not refused → `tests/test_browser_sandbox.py::test_the_printed_root_step_installs_an_absent_loader`; fixed file `.hooks/browser_engine.py`
- [x] Regression: missing libraries give one line that names them and the install step, before the browser starts, and after that step the shell passes and is not checked again; an `ldd` that fails is not noted as a pass → `tests/test_browser_install.py::test_missing_libraries_give_one_line_with_a_step_that_works`; fixed file `.hooks/browser_engine.py`

## Baseline + execution

Result: Passed
Evidence: On the branch point, after `git submodule update --init`, `uv run --no-sync pytest -n 2 -q` of `tests/test_browser_engine.py`, `tests/test_browser_sandbox.py` and `tests/test_browser_copies.py` gave 42 passed, exit 0.
Execution: One builder; the download retry, then the kernel list, the root step and the library check. All failing tests come before the first fix. The review runs through `challenge`.

## Risks + recovery

- Limit: the kernel list is not read on a machine with AppArmor in this work; the file permissions come from the Linux 6.14 source.
- Limit: a machine with no network now waits up to 30 seconds, within the caller's limit, before the download line.
- Limit: a library that is removed after a passing check is not seen, and the browser gives its own loader error.
- Limit: the install steps use `apt-get`.
- Cost: the profile check lists one folder more; a browser step on Linux reads one more file status; no hook path gets an import, a process start or a file open. The first browser step for a shell starts `ldd` one time.
- Recovery: revert the commits of this branch.

## ux_reference

N/A — no screen changes; the change is a download, two checks and their messages.

## Verification

Result: Passed
Evidence: On `develop` at `6f4e47b32` with `CI=true`: the 16 test files that name the changed module or its install step gave 548 passed, exit 0. Static, quick and the rest shard passed each gate except `source-freshness` (HTTP 403 on this machine). The red proof found the four Regression tests red on the code before the fixes. On an earlier base, before the last two repairs: the 91 test files that reach the changed module gave 2996 passed and 5 failed at the last code commit; the same 5 fail on the branch point (git 2.43 has no reftable, a uv warning in the output of a child, and a submodule listing). With `CI=true` the changed test files passed. `check --quick` and `--static` exit 0. `check --shard rest` exit 1 on `source-freshness` only (HTTP 403). The hook work measurement gave no added count and no CPU difference outside its band for each entry. The missing library names agree with the system loader in 48 of 48 runs, and `apt-get satisfy --simulate` resolved the archive's package list on an empty package state.
Review: owed. No independent review ran on this branch.
Not checked: a machine with AppArmor, macOS, a real `apt-get` install, the whole test suite.
E2E: N/A — no user journey; the command messages and the install are covered by the tests above.
Real service: N/A — the only outside call is the public download, and each request is the same as before; up to five are sent.
AI calls: N/A — none.
Retro: A check that saved its own failure as a pass was found by the second reader of the code → `tests/test_browser_install.py::test_missing_libraries_give_one_line_with_a_step_that_works` now fails for that fault.

Delivery target: Merge
Delivery: Pending — required remote proof.
