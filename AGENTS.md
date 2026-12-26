# Agent Rules: the Hard Eng repository

These rules are for building Hard Eng. The block that Hard Eng writes into a project is a different text and lives in the program.

- This branch is the from-scratch rebuild. A brief names the spec parts that govern a task. Build only what its done-line needs.
- Gate: `./gate.sh lint` and the test files that a change touches pass before every commit. CI runs the whole `./gate.sh` in parts, and no request merges until its check `gate` passed.
- After a clone: `git config core.hooksPath .githooks`, so a push runs `./gate.sh lint`. Never skip that hook.
- Never weaken the gate: no `#[allow]`, `#[expect]`, `#[ignore]` or `rustfmt::skip`; no lint level lowered; no test removed or loosened to pass. Fix the code.
- One cargo run at a time. The build machine is small.
- Tests: each proves a named outcome, with a case that passes and a planted case that fails. No test that mirrors the code.
- Check results come from a tool's own report, never from an exit code alone and never from text that an agent wrote.
- A format that another tool owns (a glob, a config file, a diff, a report) is read from that tool's machine output or with a real parser, never with a hand-written reader. An input that the program does not fully understand is refused by name or widens the pick. It is never a quiet pass.
- No code comments by default. At most one terse line for a reason that names, types and tests cannot carry.
- As little prose as possible: what the program does stands in tests and in the words that it prints. `README.md` says what Hard Eng is, and tests hold its lists of jobs, tools, commands and pages to the code. The steps of the set-up stand in `text/pages/`.
- Dependencies: newest stable version, locked in `Cargo.lock`. A new crate needs its reason in the commit message.
- Public repository: no project, client or person name, no local path and no secret in code, tests, fixtures or commit text.
- Commits: one change each. No agent as author or co-author.
- A project changes to pass Hard Eng. Hard Eng never changes to let one project pass.
