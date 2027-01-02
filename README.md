<p align="center"><img src="assets/readme/hard-eng-hero.webp" alt="Hard Eng: plan, build and verify in a loop, ship, and learn" width="100%"></p>

<h2 align="center">AI agents write the code. Hard Eng decides if it goes in.</h2>

<p align="center">It checks every change by itself, tells the agent what to repair,<br>and merges only when every check has passed.</p>

<p align="center">Works with Claude Code, Codex and Antigravity. For projects on GitHub or GitLab.</p>

```mermaid
flowchart LR
  Y(["You say<br>what you want"]) --> A["An agent<br>writes<br>the code"] --> H{{"<b>Hard Eng</b><br>checks it"}}
  H -- "wrong: what, where,<br>and the next step" --> A
  H -- "every check passed" --> M(["Merged"]) ~~~ room["room for buttons"]
  classDef room fill:none,stroke:none,color:transparent
  class room room
  classDef a fill:#e7edf2,stroke:#4b6477,color:#14212b
  classDef h fill:#0f6478,stroke:#082f3a,color:#ffffff
  classDef m fill:#dcf1dd,stroke:#3f7d3a,color:#14330f
  class Y,A a
  class H h
  class M m
```

| **35** | **0** | **2 seconds** | **300** |
| :---: | :---: | :---: | :---: |
| kinds of checks, from leaked passwords to slow database calls | times it stopped good work, in 36 trial runs of correct work | to check a small edit in a real web app, each time the agent stops | words are all that an agent must read at its start |

### It does not ask agents to behave. It makes them.

| When an agent… | Hard Eng… |
| --- | --- |
| writes a test that proves nothing | runs the test of a fix on the old code, where it must fail |
| tries to go around a check | refuses the command, and GitHub checks again on its own |
| makes the same mistake again | asks what it assumed, tested; a fault that got through needs a test or rule |
| gets the same review point again | asks for another design, then reads only a smaller branch |
| waits for slow checks | reuses what passed, and runs only what the change reaches |
| adds a feature to Hard Eng | must pass a new test that fails on the last public version |

[Why](#why) · [Example](#example) · [Checks](#checks) · [Stacks and tools](#stacks-and-tools) · [How a change travels](#how-a-change-travels) · [Hard problems](#hard-problems) · [Architecture](#architecture) · [Learning](#learning) · [Start](#start) · [Limits](#limits)

---

## Why

I wanted agents that write, test and merge code on their own, without me in the middle.

That needs a middle that is strict: on security, on speed, on database calls, on tests. I may look at the plan and at the review. I do not have to.

## Example

*An agent adds two small functions. They look fine. This comes back:*

```text
src/orders.ts:14 hot-path-await-in-loop: each pass waits for its own read.
                 Read the list with one request, or start the reads together with a limit
src/orders.ts:22 TS18047: 'order.note' is possibly 'null'.
src/orders.ts:12 no test reaches this line
Next step: fix the findings above, then run hard-eng check again.
```

(Shortened from a real run of `check` and `verify`.) In plain words: this gets slower with each order, this crashes on an order without a note, and nobody tested it. The agent reads the list, repairs all of it in one go, and only then may it push.

## Checks

*Eleven parts of the work, and what each one stops.*

| Part | Stops, for example |
| --- | --- |
| **Security** | a key in the code, a vulnerable package, a request to a URL that a user typed (SSRF) |
| **Types and lint** | a missing `null` case, a React hook in the wrong place, a comment that switches a check off |
| **Tests** | a new line that no test reaches, a test that was removed or made weaker, a retry that hides a fault |
| **Speed** | a query for each row of a list (N+1), calls that wait for each other for no reason, a needless render |
| **Database** | the same query run twice in one request, a query for a column that does not exist (Supabase, Appwrite) |
| **Schema changes** | a step that deletes data, or breaks the code that still runs |
| **Structure** | dead code, copied code, one list kept in two files, a page that builds its own button |
| **Screens** | text that is cut off, a page that jumps while it loads, a button that cannot be reached by keyboard |
| **AI calls** | a prompt or a model that changed with no new test of its answers (eval) |
| **Deploys** | a pull request that deploys to production, a setting that live does not have, an Appwrite function that triggers itself endlessly |
| **Documents** | a link, a file name or a command that leads nowhere |

Screens are opened in Chrome at three widths, with their data held back, failed and released. More than 60 things are measured there, and accessibility up to WCAG 2.2 AA. They are opened in WebKit too, the engine of Safari, at the width of a phone.

<details>
<summary><b>All 35 jobs</b>, by name</summary>

| Job | Runs in | Tool | Judges |
| --- | --- | --- | --- |
| `js-format` | check | Bun | format of JavaScript and TypeScript |
| `js-lint` | check | Bun | lint, with accessibility, React and Next.js rules |
| `js-types` | check | Bun | types of TypeScript, in strict mode |
| `react` | check | React Doctor | renders, effects, state |
| `dead-code` | check | Fallow | unused files, exports and packages, copies |
| `js-test` | verify | Bun | the tests that the change reaches |
| `changed-lines-covered` | verify | Bun | new lines that no test runs |
| `test-rules` | verify | Fallow and own code | removed tests, slow tests, complex code with thin tests |
| `deno-types` | check | Deno | types of Deno code |
| `deno-test` | verify | Deno | tests of Deno code |
| `deno-lines-covered` | verify | Deno | new lines that no test runs |
| `py-format` | check | Ruff | format of Python |
| `py-lint` | check | Ruff | lint of Python |
| `py-types` | check | Pyrefly | types of Python |
| `py-whole` | check | Vulture, deptry, jscpd | dead code, packages, copies |
| `py-test` | verify | pytest | tests of Python |
| `py-covered` | verify | coverage | new lines that no test runs |
| `dart-format` | check | Dart SDK | format of Dart |
| `dart-analyze` | check | Dart SDK | types and lint of Dart |
| `dart-lint` | check | flutter_skill_lints | rules for Flutter and Riverpod |
| `dart-dead-code` | check | dart-decimate | unused Dart code, copies |
| `dart-test` | verify | Dart or Flutter SDK | tests of Dart and Flutter |
| `dart-lines-covered` | verify | Dart or Flutter SDK | new lines that no test runs |
| `apple` | verify | Xcode, on a Mac at GitHub | build and tests of Swift code |
| `styles` | check | Bun | syntax of stylesheets |
| `shell` | check | ShellCheck | shell scripts |
| `workflows` | check | actionlint, zizmor | GitHub workflows, and their security |
| `secrets` | check | Kingfisher | keys and passwords |
| `packages` | check | OSV-Scanner | vulnerable packages |
| `risky-code` | check | Opengrep | injection, unsafe addresses, weak crypto |
| `own-rules` | check | own code, ast-grep | the rules in [`rules/`](rules/), and those for schema, queries, deploys, settings and documents |
| `switch-offs-added` | check | own code | comments and settings that switch a check off |
| `design` | check | own code | new parts of the design library, and pages that use its templates |
| `screens` | verify | agent-browser, Chrome, WebKit | the changed pages, before and after |
| `database-calls` | verify | own code | what each request in a test asks the database |

</details>

## Stacks and tools

*It knows these languages, and it brings the right tools for each.*

Each tool has a fixed version and a checksum, so each machine gets the same answer. Only Python, the Dart or Flutter SDK and Xcode are your own.

| Stack | Format and lint | Types | Tests, coverage | Whole project |
| --- | --- | --- | --- | --- |
| **TypeScript, JavaScript** | Bun | Bun | Bun | Fallow |
| **React, Next.js** | Bun | Bun | Bun | Fallow, React Doctor |
| **Deno** | Bun | Deno | Deno | |
| **Python** | Ruff | Pyrefly | pytest, coverage | Vulture, deptry, jscpd |
| **Dart, Flutter** | Dart SDK, flutter_skill_lints | Dart SDK | Dart and Flutter SDK | dart-decimate |
| **Swift** | | Xcode | Xcode | |
| **Shell scripts** | ShellCheck | | | |
| **GitHub workflows** | actionlint, zizmor | | | |
| **CSS, SCSS, Less** | Bun | | | |

- **Every project:** Kingfisher for secrets, OSV-Scanner for packages.
- **Risky code:** Opengrep, for Python, TypeScript, JavaScript, Docker, Terraform and Kubernetes, with some rules for Dart and Swift.
- **Browser tests:** Playwright, when the project has it. `.he/hard-eng scripts` starts them.
- **Backends:** Supabase, Appwrite, Prisma, Drizzle and plain SQL for PostgreSQL, MySQL and SQLite.

## How a change travels

*A row of gates. No person has to stand there, and each one can send the change back.*

```mermaid
%%{init: {"flowchart": {"rankSpacing": 22, "nodeSpacing": 18, "padding": 8}}}%%
flowchart LR
  B["<b>plan, build</b><br>the agent"] --> C{{"<b>check</b><br>each turn"}}
  C --> V{{"<b>verify</b><br>the tests"}} --> R["<b>review</b><br>a second<br>agent"]
  R --> G{{"<b>GitHub</b><br>checks<br>again"}} --> D{{"<b>decide</b><br>is all<br>proved?"}} --> M(["<b>merge</b>"]) ~~~ room["buttons"]
  classDef room fill:none,stroke:none,color:transparent
  class room room
  C & V & D -. "faults" .-> B
  classDef a fill:#e7edf2,stroke:#4b6477,color:#14212b
  classDef h fill:#0f6478,stroke:#082f3a,color:#ffffff
  classDef m fill:#dcf1dd,stroke:#3f7d3a,color:#14330f
  class B,R a
  class C,V,G,D h
  class M m
```

| Gate | What runs | How long |
| --- | --- | --- |
| Before a shell command | the guard: no `--no-verify`, no force push to the base branch, no killing of another agent's process | 3 ms |
| End of a turn | `check`, without the slow parts | about 2 s after an edit, 0.02 s without one |
| Push | are the proofs of `check` and `verify` there? | 0.1 s in a small project, with stored proofs |
| Pull request | `check` and `verify` again on GitHub | depends on your tests |
| Merge | `decide` reads the proofs that GitHub itself wrote | seconds |

A release, a deletion and a change of live data still wait for a person's yes: the guide says so, and the guard refuses the usual commands for it. `decide` leaves a change to the GitHub workflow that judges to a person.

## Hard problems

*What was hard to get right, how it is solved, and what comes out.*

| Problem | Answer | Result |
| --- | --- | --- |
| Agents go in circles: repair one fault, meet the next | every fault in one answer, with file, line and next step | the agent repairs them in one go |
| A strict check stops good work | the rules are tried on bad **and** good code, and each part on more than 70 cases from real projects | 0 wrong stops in 36 runs of correct work |
| A strict check is slow | only what the change reaches, and nothing twice that has passed | about 2 seconds at the end of a turn |
| A Git command throws away unsaved work | before it runs, changed and untracked files, secrets too, are copied to Hard Eng's data folder, up to 2,000 files, 100 MB and one second; a copy goes at the first copy or check after 14 days | the command runs, and in Claude Code and Codex one line says where the copy is |
| An agent goes around the check | a guard reads each shell command, also inside `sh -c`, `eval`, `python -c` and `node -e`, and `decide` takes only proofs from GitHub's own run | `--no-verify`, a hooks path outside the project, a new `gh` alias, a merge through `gh pr merge` or `gh api` are refused |
| A green test that tests nothing | mutation testing: `.he/hard-eng faults` plants small faults in TypeScript and JavaScript and runs the tests | each planted fault that no test finds is named by file and line |
| Old code has thousands of findings | they are counted once, and only new ones stop a change | the count goes down with each ordinary request |

**How this was measured:** [`evals/`](evals/) has 24 tasks for an agent: half are correct work, half hide a fault. Each one ran three times, and code graded the answers. 69 of 72 were right (25 December 2026).

**How Hard Eng holds itself:** each new feature in its release notes needs a new test that fails on the last public version and passes on the new one. A version goes into main only after a run beside the last public one on the same real cases, with its pass written down. Tests hold this page to the code too: its job table, the tools of its tables, builds, counts of code and drawings.

**What stands behind it:** more than 200,000 lines of Rust in the program, and 5,000 tests that hold it.

## Architecture

*One program on your own machine. No server of ours, and no account with us.*

```mermaid
flowchart LR
  subgraph L["Your machine"]
    K["Agent client"] -- "hooks" --> E["<b>hard-eng</b><br>one Rust<br>program"]
    E --> T["Its own<br>tools, fixed<br>by checksum"]
    E <--> S[("Proofs, by<br>the content<br>of the files")]
  end
  subgraph H["GitHub"]
    W["check and<br>verify again"] --> Q[("Proofs of<br>GitHub's<br>own run")]
  end
  L -- push --> W
  Q --> D{{"decide,<br>then merge"}} ~~~ room["buttons"]
  classDef room fill:none,stroke:none,color:transparent
  class room room
  classDef a fill:#e7edf2,stroke:#4b6477,color:#14212b
  classDef h fill:#0f6478,stroke:#082f3a,color:#ffffff
  class K,T,S,Q a
  class E,W,D h
```

- **Pinned.** `.he/hard-eng.lock` names the program by its SHA-256. Each clone and GitHub run the same build.
- **Never twice.** A proof belongs to the exact content of the files, the tools and the settings. What passed is not run again for the same content. GitHub judges each pull request itself.
- **Only what changed.** It reads the imports of the project and runs the tests that reach the change.
- **It reads code as code.** Rules work on the syntax tree of 11 languages, not on text.
- **Small footprint.** It writes one folder `.he/`, `hard-eng.json`, the hooks, a block in `AGENTS.md` and one GitHub workflow. All of it is plain text.
- **Little to read.** An agent gets about 300 words of rules at its start. The rest comes when it is needed.

## Learning

*The same mistake should not happen twice.*

1. **It counts.** When a fault comes back after an edit, the program asks the agent for the cause.
2. **It becomes a check.** A type, a rule or a test that fails on the fault and passes on the repair.
3. **Text comes last.** Only what code cannot decide becomes a line in a guide.

## Start

You need Git and `curl`. Give your agent the address of this page and say "install this", or run this in the top folder of the project:

```sh
from=https://github.com/sgaabdu4/hard-eng/releases/latest/download
mkdir -p .he
curl -fsSL "$from/hard-eng.lock" -o .he/hard-eng.lock
curl -fsSL "$from/fetch.sh" -o /tmp/fetch.sh
sh /tmp/fetch.sh .he/hard-eng.lock /tmp/hard-eng-first/hard-eng
/tmp/hard-eng-first/hard-eng read start
```

It gets the program, compares its checksum, and shows the next steps. After that, start it as `.he/hard-eng`.

**A new project**, in an empty folder: put `new` in place of `read start` in the last line. "Install this" asks for the whole start there: your agent needs the GitHub program `gh`, signed in, and makes a **private** repository on GitHub, commits and pushes Hard Eng's own files, sets the rules of the branch where your plan of GitHub has them, and then asks you what it needs for the plan. Files that you had in the folder stay on your machine. Say "without GitHub" if you want none; that is `new --local`.

| Later | Command |
| --- | --- |
| Take a new version | `.he/hard-eng read update` |
| See each setting | `.he/hard-eng read settings` |
| See each command | `.he/hard-eng help` |

## Limits

- Runs on Macs with Apple silicon and on Linux with an Intel or AMD processor. There is no build for Windows, an Intel Mac or Linux on ARM.
- WebKit runs on Linux only.
- The copy before a Git command leaves out ignored files, submodules, inner repositories and a staged text that differs from its file. Copies go sooner when all pass 1 GB.
- It runs no tests of Go, Rust, Java, Kotlin, Ruby or other languages it does not judge. It names such files.
- It opens web pages only, not the screens of a phone app, and builds no Xcode project outside a Flutter app.
- On GitLab, `delivered`, `request closes` and the check of an iPhone app are not there yet.
